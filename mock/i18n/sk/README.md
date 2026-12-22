# hio_mock

Deterministický chaotický backend hio, ktorý jednotlačidlej udalostnej slučke poskytuje reprodukovateľnú injekciu chýb, čisto pamäťový súborový systém a sieť, ako aj manuálne posúvané hodiny. Umiestňuje odosielanie, dokončenie, zrušenie a recykláciu operácií s dokončením do jedného testového cyklu, čím umožňuje opakovane overiť cesty zero-copy, prenájmu bufferov a recyklácie strán bez skutočného jadra.

## Hodnotenie výkonu

${ ./bench.md }

## Hlavné vlastnosti

- Inekcia závad na jednom jadre: všetky operácie sa radia do frontu na jednom vlákne; podľa semienka sa vstrekuje rozporiadkové dokončovanie, krátky prenos, vyčerpanie spravovaných buffrov a opoždčené dokončenia.
- Stránkovaná tabuľka slotov: `PagedSlab` ukladá 64 slotov v behu do strán po 4 kB; úplne prázdne stránky sa uvoľňujú pri cyklickom alebo ručnom uvoľňovaní podľa hladiny exponentiálne posunutého priemeru (EWMA); uvoľnenie zvýši `gen_floor`, takže opoždčené dokončenia netrafia opätovne použité sloty.
- Dvojfázový zero-copy: `tcp_send_zc` najprv prijme dokončenie so znakom `MORE`, buffer sa stále drží jadrá, až potom `NOTIF` prebudí úlohu a vráti ten istý blok; keď sa úloha zahodí, token `hio_slab::RawGuard` ponechá vlastníctvo v sloti, uvoľnenie nastane až po príchode oznámenia.
- Zrovnanie funkcií: `cap()` deklaruje len skutočne implementované funkcie, pamäťová sieť nemá jadrový TLS popisovač, preto `ktls` je false.
- Čisto pamäťový backend: `MockFs` uchováva strom adresárov a obsah súborov, `MockNet` prepája koncové body prúdov pomocou bajtových krúžkových vyrovnávacích pamätí; datagramy podporujú dávkové odosielanie a prijímanie, offload segmentácie, odosielanie a prijímanie v pripojenom režime (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL a bity explicitného oznamovania zahlcenia.
- Injekcia signálov v pamäťovom stave: `SignalState` udržiava monitorovanie `MockSignal` voľným zoznamom slotov, `inject_signal` a `inject_signal_err` zaiskujú doručovanie aj poruchy podľa bitmapy signálov, medzi po sebe idúcimi `await` nedochádza k strate udalostí, bez systémových volaní ani atómových pokynov.
- Manuálne hodiny: `MockClock` nečíta systémový čas; testovací cyklus ho posúva po krokoch a každý krok zvýši čas o jeden milisekundu.
- Reprodukcia podľa semienka: rovnaké semienko v `ChaosCfg` generuje rovnakú sekvenciu závad; počítadlá a zmeny strán slotov možno porovnávať krok za krokom.

## Rozmiestnenie súborov

| Súbor                    | Obsah                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exporty modulov; verejné rozhranie sa importuje z koreňa balíka.                                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` a náhodný tok.                              |
| `src/clock.rs`           | `MockClock` a konštanta nanosekúnd na milisekundu.                                                       |
| `src/wake.rs`            | `MockWake`, vláknomiestny register budenia a číslo riadiaceho vlákna.                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` a voľný zoznam signálových slotov.                                |
| `src/topo.rs`            | `MockTopo` a fixné rozloženie 12 procesorov.                                                             |
| `src/fs/`                | Čisto pamäťový strom adresárov `MockFs` a popisovač `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementácie `FsExtDriver` a `FsBulkDirDriver` v pamäti.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` a `MockUnboundSock`.                              |
| `src/net_ext.rs`         | Ladenie, nahliadanie a hašované datagramy pre `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulácie `ProcSpawnDriver`, `ShmDriver` a `TtyDriver` a tiež `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulácie `MountWatchDriver`, `WatchDriver` a `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` a počítadlá rozšíreného vstrekovania chýb.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, fronta operácií a rôzne asynchrónne úlohy.                        |
| `examples/mock_chaos.rs` | Úplná ukážka: topológia, nulový prenos, zrušenie, súbory, prenajaté buffery, uvoľňovanie strán a hodiny. |

## Použitie a rozhranie

```rust
//! Napáhanie deterministického chaotického backendu na jednom vlákne: spoznanie simulovanej topológie, odosielanie dvojfázovým zero-copy,
//! zrušenie future, kým jadro stále drží buffer, prúdenie simulovaného súboru do simulovaného socketu,
//! prenájom správaného príjmového bufferu a zmršťovanie 4 kB slotových strán.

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

/// Semienko reprodukovateľného toku chýb.
const SEED: u64 = 0x5eed_cafe;
/// Zaťaženie pre demonštráciu zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Zaťaženie pre zápis do simulovaného súboru.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Zaťaženie pre správané prijímanie.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Počet nanosekúnd v jednom simulovanom milisekundu.
const NS_PER_MS: u64 = 1_000_000;
/// Počet odoslaných slotov v demonštrácii zmršťovania strán, viac ako dve 4 kB stránky.
const BURST_CNT: usize = 130;

/// Opýtenie `fut` medzi krokmi slučky až do dokončenia.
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

/// Vytlačenie topológie 12 CPU a dvoch uzlov a jedno umiestnenie jadra.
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

/// Vykonanie dvojfázového zero-copy odoslania a vrátenie toho istého bufferu.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Prvá fáza: jadro odosla `MORE` a buffer zostane zachovaný.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Druhá fáza: `NOTIF` prebudí future a vráti ten istý buffer.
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

/// Zahodenie zero-copy future, kým jadro stále drží buffer.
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

  // Future už neexistuje, ale slot stále drží buffer.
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

/// Zápis do simulovaného súboru, rezervácia miesta a prúdenie do simulovaného socketu.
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

/// Prenájom správaného príjmového bufferu s tolerovaním vložného vyčerpania.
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

/// Vyplnenie niekoľkých slotových strán, následne vrátenie voľných strán alokátorovi.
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
  // Čakanie na príchod a zahodenie oneskoreného dokončenia pre recyklovanú stranu.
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

/// Prečítanie dvoch hodín a manuálne posúvanie času drivera.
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

/// Vytlačenie počítadiel zaznamenaných chaotickým engineom.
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

Úplnú spustiteľnú ukážku nájdete v [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Rozhranie

### Riadiaci prvok a platforma

`MockPlatform` implementuje `Platform`: `probe_topo` vráti `MockTopo`, `new_driver` vráti riadiaci prvok a úchytke na budenie; asociačné typy `Topo`, `Wake` a `Driver` sú `MockTopo`, `MockWake` a `MockDriver`.

`MockDriver` drží celý stav testovacieho cyklu a dá sa používať iba na vlákne, ktoré ho vytvorilo.

- `new` / `with_chaos`: Vytvorí pokojový ovládač podľa `DriverCfg` alebo ovládač s explicitnou konfiguráciou chaosu; obe verzie vrátia `Rc<Self>` a `MockWake`. Neplatná geometria `DriverCfg` bude odmietnutá s `InvalidInput` ešte pred registráciou akéhokoľvek stavu ovládača.
- `tick`: vloží do frontu čakajúce operácie a posúva o jeden krok; vráti počet dokončených operácií v tomto kroku.
- `advance_clock` / `now_ns`: manuálne posúvanie alebo čítanie simulovaného času.
- `chaos_stat`: vráti snímku počítadiel.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: počet slotov v behu, počet strán 4 kB, spodná hranica generácie a kumulatívny počet uvoľnených strán.
- `raw_wait_slot_cnt`: Pôvodný počet slotov čakania na pripravenosť; nula znamená, že nedošlo k úniku slotov.
- `tcp_pair` / `uds_pair`: vytvorí pair pripojených koncových bodov prúdu.
- `set_direct_io`: výber, či sa akceptuje otvorenie bez bufferu.
- `take_wake_cnt` / `take_wake_record`: prečíta a vynuluje lokálne záznamy o budení; druhý vráti aj najnovšie zdrojové jadro, na ktorom sa `wake_from_core` zaregistrovalo na vlákne vlastníka.
- Implementácia `Clock`: `now_ns` prepošle na simulované hodiny.
- Implementácia `IoDriver`: `flush_submit` presunie dočasnú frontu, `submit_wait` posunie len jeden virtuálny krok a ignoruje `timeout`, `reclaim_idle` ihneď recykluje voľné stránky, `local_wake` vráti úchyt na prebúdzenie smerujúci do tejto slučky. Mock neparkuje skutočné vlákna: stav siete a súborov patrí vláknu vlastníka, medzi krokmi neexistuje externý zdroj, ktorý by operácie dokončil; diaľkové prebúdzenie len `unpark` vlákna vlastníka, pozorovateľné je až pri skutočnom parkovaní. Skutočné blokovanie by okrem toho porušilo determinizmus a znemožnilo kontrolu v Miri, preto sémantika čakania vyžaduje, aby volajúci opakoval opytovanie dokončenia a znova posunul, nemožno ju chápať ako blokovaciu sémantiku jadrového `submit_wait`.
- Zároveň implementuje `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` a `FsDriver`; požiadavky na súbory a sokety sa radia do toho istého frontu operácií v behu.

### Chaos konfigurácia a počítadlá

`ChaosCfg` popisuje miery závad; percentuálne polia sa pri nastavení metódami `with_*` orežú na 100.

- `seed`: semienko pre reprodukovateľný náhodný prúd.
- `reorder_pct`: percento rozporiadkového dokončovania.
- `short_io_pct`: percento skratených prenosov.
- `short_max_len`: maximálny počet bajtov pri skrátenej transmisii.
- `enobufs_pct`: percento neúspechov alokácie spravovaných buffrov.
- `zc_notif_delay_max`: maximálny počet tikov oneskorenia pred oznámením o prenose bez kopírovania; typ zaručuje nenulovú hodnotu.
- `stale_cqe_pct`: percento opoždčených dokončení, ktoré sa ponechajú.
- `reclaim_every_tick`: po kolko taktov sa uvoľnia idle stránky; nula znamená vypnuté.
- `new`: pokojná konfigurácia bez inekcie závad; `Default` je ekvivalentné `new(0)`.
- `stress`: intenzívna konfigurácia – 40 % rozporiadkovanie, 35 % skrátené prenosy, limit skráteného prenosu 64 B, 15 % vyčerpanie, oneskorenie notifikácie 3 takty, 30 % opoždčené dokončenia, uvoľňovanie každých 16 taktov.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: postupné prepísanie príslušných polí.

`ChaosStat` ukladá počítadlá: `submit_cnt` počet odoslaní, `complete_cnt` počet dokončení, `reorder_cnt` počet porušení radu, `short_io_cnt` počet skrátených prenosov, `enobufs_cnt` počet vyčerpaní (započítané sú vyčerpanie poolu aj vložné vyčerpanie), `zc_more_cnt` počet prvých dokončení so znakom `MORE`, `zc_notif_cnt` počet dokončení oznámením, `cancel_cnt` počet zahodených úloh v behu, `orphan_drop_cnt` počet uvoľnených osirelých slotov (započítané sú osirelé sloty uvoľnené pri dokončení aj neosvojené konecové body uvoľnené pri destruktácii ľubovoľného vlákna), `stale_cqe_injected_cnt` počet vložených oneskorených dokončení, `stale_cqe_ignored_cnt` počet zahodených oneskorených dokončení, `reclaim_page_cnt` počet recyklovaných strán.

`is_enobufs` určí, či je chýba vložným vyčerpaním: zaradenie do `OutOfMemory` a systémový kód rovný vložnému označeniu `105`. Hodnota chyby má nulovú alokáciu, vyčerpanie poolu aj vložné vyčerpanie vracajú tú istú chybu.

### Topológia

`MockTopo` simuluje 2 uzly s nehomogenným prístupom k pamäti (NUMA); každý uzel má 2 výkonné jadrá a 2 jadrá energetickej účinnosti, každé výkonné jadro má 2 súrodencov hyperthreadingu – spolu 12 logických procesorov.

- `new` / `with_cpu_li` / `Default`: vytvorí výchozie rozloženie, prípadne podľa zoznamu procesorov zadaného volajúcou stranou.
- `reset_pin`: vymaže záznam o viazaní jadra pre aktuálne vlákno.
- `Topology`: `probe` vráti fixné rozloženie, `allowed_cpu_li` vráti zoznam procesorov, `pin_current` zaznamená aktuálny procesor, `pin_verify` skontroluje záznam.

### Budenie

`MockWake` je medzivraková úchytka na budenie, implementuje `RemoteWake`.

- `wake` / `wake_from_core`: na vlákne vlastníka zvýši počítadlo; `wake_from_core` navyše zapíše zdrojové jadro; na inom vlákne oba volajú iba `Thread::unpark` a nemenia register.
- Budenie, ktoré príde po deštrukcii riadiaceho prvku, nevytvorí nový register; vláknomiestny register nenecháva rezíduum.
- `MockDriver::take_wake_record` prečíta a vynuluje počítadlá aj najnovšie zdrojové jadro; `take_wake_cnt` vráti iba počítadlo, pričom ten istý záznam sa tiež vynuluje.

### Hodiny

`MockClock` je monotonné hodiny, ktoré nečítajú systémový čas.

- `new`: zastavené na nule.
- `now_ns` / `tick_cnt`: aktuálny počet nanosekúnd a počet vykonaných krokov.
- `advance` / `advance_ns`: posúvanie o časový interval alebo o počet nanosekúnd, so sýteným sčítaním.
- `step_tick`: posúva o zadaný počet nanosekúnd a zvýši počet krokov o 1.
- `Clock::now_ns`: rovnaké meno ako vlastná metóda, prepošle na ten istý údaj.

### Súborový systém

`MockFs` je čistá pamäťová implementácia za `FsDriver`: koreňový adresár je `/`, cesty sa delia podľa `/` a `\` a rozuzľujú `.` a `..`; každý otvorený súbor má priradenú úchytku, zoznam adresárov sa triedi podľa mena. `MockFile` je číslovaná úchytka, implementuje `Debug`.

- Pri otvorení sa overia `direct`, `create`, `create_new` a `truncate`; nadradená cesta musí byť adresár. Exkluzívne vytvorenie pri obsadenom mene (vrátane visiacich symbolických odkazov) vráti `AlreadyExists` a koncový odkaz sa nesleduje.
- Otvorenie iba v režime pripojenia automaticky udelí právo na zápis a zápis sa vždy vykoná na koniec súboru; nový súbor sa vytvorí s povoleniami odovzdanými volajúcim, bez aplikovania umasku hostiteľa; opätovné otvorenie nezmení existujúce povolenia.
- Práva na čítanie a zápis sa overujú podľa režimu otvorenia; zápis v režime pripojenia sa vykoná na koniec súboru; neprázdny zápis rozšíri súbor doplnením nulami; prázdny zápis vráti nulu bez zmeny dĺžky ani časovej pečiatky; `file_alloc` iba rezervuje kapacitu; `file_set_len` upraví dĺžku; dĺžka presahujúca adresný priestor bude odmietnutá a zlyhanie rezervácie vráti chybu nedostatku pamäte.
- Registrované surové rukovatele si zachovajú režim otvorenia a životnosť inode z okamihu registrácie; prevziať sa dajú iba raz a zatvorenie po prevzatí uvoľní pôvodnú referenciu.
- Operácie s adresármi zahŕňajú vytvorenie, rekurzívne vytvorenie, mazanie súboru, mazanie prázdneho adresára, premenovanie, synchronizáciu adresára a zoznamovanie; koreňový adresár nie je možné zmazať ani premenovať; premenovanie nedovolí presunúť adresár do vlastného podstromu.
- Ak cesta nie je platné UTF-8, rozsah presiahne adresový priestor alebo adresár nie je prázdny, mapuje sa na príslušné `io::ErrorKind`.

Súvisiaci typ `File` pre `FsDriver` je `MockFile`, metódy zahŕňajú `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ako aj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` pre `SendFileDriver` prečíta zadaný rozsah z simulovaného súboru a zapíše do koncového bodu prúdu; vráti skutočný počet bajtov.

### Pool buffrov a sokety

`MockBufPool` sa vytvára cez `NetDriver::buf_pool_new`; ukladá fixný počet nulovo inicializovaných blokov.

- `total_cap` / `buf_len` / `free_cnt`: celkový počet blokov, počet bajtov na blok a aktuálny počet voľných.
- Zlyhanie získania bloku hlási `ENOBUFS`, vložné vyčerpanie privedie k tej istej chybe; `buf_acquire` a jednotlivé cesty správaného prijímania zdieľajú ten istý vložný počet, preto vyčerpanie poolu pri správanom UDP prijímaní je v mocku rovnakým spôsobom viditeľné.
- `MockManagedBuf` je požičaný blok: `as_slice` vráti inicializovanú prednú časť, `cap` vráti kapacitu celého bloku; implementuje `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` a `SetLen`; pri deštrukcii vráti blok do poolu.

`MockSock` je úchyt socketu zaregistrovaný v driveri. `MockUnboundSock` je úchyt otvorený driverom, ale ešte nepredaný udalostnej slučke; `sock_adopt` skontroluje driver a vlákno vlastníka, cudzí úchyt hlási `Unsupported`; prijatý, ale neosvojený úchyt sa pri destruktácii v tomto aj v inom vlákne zapíše číslo konecového bodu do zdieľanej uvoľňovacej fronty drivera, ktorá ho uvoľní v ďalšom kroku, v súlade s kontraktom `Send` a lineárneho vlastníctva pre `UnboundSock`.

Metódy `NetDriver` sú `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`; dve metódy pre prevzatie zo štandardných socketov vracajú `Unsupported`.

`TcpDriver` prepisuje `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`; `tcp_connect_with` sa najprv pripojí a potom odošle vyrovnávaciu pamäť. Pripojenia prijaté zástupným počúvaním používajú cieľ pripájajúceho sa klienta ako miestnu adresu; po vyčerpaní dočasných portov sa pri viazaní hlási `AddrInUse`. Vyvolanie accept na tokovom sokete bez predchádzajúceho volania `listen` sa dokončí s `InvalidInput`.

`UdpDriver` implementuje `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` a `udp_send_gso`; navyše poskytuje neblokujúce `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` a `try_send_gso`. `udp_recv_meta_from` a dávkové cesty reportujú rovnaké metadáta: `len` neprekračuje kapacitu prijímacej vyrovnávacej pamäte, `truncated` označuje, že datagram bol skrátený, a veľkosť segmentu aj bity ECN sa zachovávajú bezo zmien; predvolená metóda `udp_recv_managed_from` získava bloky prostredníctvom `buf_acquire` a zdieľa mechanizmus vstrekovania vyčerpania s ostatnými spravovanými získavaniami blokov. Predvolená veľkosť užitočného zaťaženia segmentu je 1472 bajtov, efemérne porty pre datagramy sa prideľujú od 50000 a pri ich vyčerpaní vráti operácia viazania chybu `AddrInUse`.

`UdsDriver` pokrýva `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`; tabuľka naslúchania po ceste zaručí, že rovnaká cesta sa dá pripojiť iba raz; lokálna adresa sa označuje nepoužitou adresou.

### Rozšíraná simulácia chaosu

- `ExtChaosCfg` a `ExtChaosStat`: injekuia prebytku monitorovania adresárov (`watch_overflow_pct`), porušenia poradí (`watch_reorder_pct`), konfliktov byte-lockov (`lock_conflict_pct`), horného limitu kvóty UDS handlesov (`handle_quota_cap`) a orezania riadiacich správ (`cmsg_trunc_pct`).
- Zmluva o krytí: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, pevné odkazy, symbolicke odkazy, rozsahové zámky, časové pečiatky a vektorový vstup/výstup), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` a `TtyDriver`, všetky udržiavajú jednójadrový režim bez systémových volaní a sú prispôsobené prísnej kontrole Miri.
- Zodpovedajúce popisovače: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` vracia `MockSpawnRecord` pre daný pid, ktorý zaznamenáva program, argumenty, prostredie, pracovný adresár, zdedené popisovače, doručené signály a stav pozastavenia.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
