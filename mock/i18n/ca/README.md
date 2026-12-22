# hio_mock

El backend de caos determinístic de hio proporciona injecció de falles reprodudible, un sistema d'arxius i una xarxa purament en memòria, i un rellotge d'avançament manual per al bucle d'esdeveniments d'un sol nucli. Posa la presentació, la completació, la cancel·lació i la recollida de les operacions de completació dins del mateix bucle de proves, de manera que els camins de còpies zero, prèstec de bufors i recollida de pàgines es puguin verificar repetidament sense un nucli real.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Injecció de falles de nucli únic: totes les operacions es cerquen al conductor del mateix fil i, segons la llavor, s'injecten completaments en desordre, transferències curtes, esgotament del búfer gestionat i completaments tardans.
- Taula de ranures paginades: `PagedSlab` allotja 64 ranures en trànsit en pàgines de 4 KB; les pàgines completament buides es lliberen en la recuperació periòdica o manual segons el nivell de mitjana mòbil exponencial; la recuperació fa pujar `gen_floor` i els completaments tardans no acerteixen ranures reutilitzades.
- Còpies zero en dos etapes: `tcp_send_zc` rep primer una completació amb `MORE`, el bufó continua sent retent pel nucli, i a continuació `NOTIF` desperta la tasca i li retorna el mateix bloc; quan la tasca es descarta, el testimoni `hio_slab::RawGuard` manté la propietat a la ranura i només es libera quan arriba la notificació.
- Alineació de capacitats: `cap()` només declara les capacitats de la implementació real; la xarxa en memòria no té descriptors TLS de nucli, per tant `ktls` és fals.
- Backend purament en memòria: `MockFs` desa l'arbre de directoris i el contingut dels fitxers; `MockNet` connecta els punts d'extrem de flux amb anells d'octets. Els datagrames admeten enviament i rebuda per lot, alliberament de segmentació, enviament i rebuda connectats (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL i bit de notificació explícita de congestió.
- Injecció de senyals en memòria: `SignalState` manté les subscripcions de `MockSignal` mitjançant una llista lliure de llocs, i `inject_signal` i `inject_signal_err` llastrellen la entrega i les falles segons el mapa de bits del senyal, sense perdre esdeveniments entre `await` consecutius, i sense crides al sistema ni instruccions atòmiques.
- Rellotge manual: `MockClock` no llegeix l'hora del sistema operatiu; el bucle de proves el fa avançar pas a pas i el conductor avança un mil·lisegon fix per pas.
- Reproducible amb llavor: la mateixa llavor de `ChaosCfg` genera la mateixa seqüència de falles; els comptadors i els canvis de pàgines de ranures es poden comparar pas a pas.

## Disposició dels fitxers

| Fitxer                   | Contingut                                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportació de mòduls; les interfícies públiques s'importen des de l'arrel del paquet.                                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` i fluxos aleatoris.                    |
| `src/clock.rs`           | `MockClock` i la constant de nanosegons per mil·lisegon.                                                                |
| `src/wake.rs`            | `MockWake`, registre local de fil de desperts i número de conductor.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` i la llista lliure de llocs de senyal.                                |
| `src/topo.rs`            | `MockTopo` i disposició fixa de 12 processadors.                                                                        |
| `src/fs/`                | `MockFs`: arbre de directoris purament en memòria i manipuladors `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementacions en memòria de `FsExtDriver` i `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` i `MockUnboundSock`.                                             |
| `src/net_ext.rs`         | Ajust, exploració i datagrames dispersos de `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulació de `ProcSpawnDriver`, `ShmDriver` i `TtyDriver`, i també `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulació de `MountWatchDriver`, `WatchDriver` i `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` i comptadors d'injecció de fallades per extensió.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, cua d'operacions i tasques asíncrones diverses. |
| `examples/mock_chaos.rs` | Demonstració completa: topologia, còpia zero, cancel·lació, fitxers, búfers llogats, recuperació de pàgines i rellotge. |

## Ús i interfícies

```rust
//! Impulsa el backend de caos determinístic en un sol fil: sondeja la topologia simulada, envia amb còpies zero en dos etapes,
//! cancel·la el futur mentre el nucli encara reté el bufó, envia el fitxer simulat en flux al socat simulat,
//! lloga un bufó de rebuda gestionada i redueix les pàgines de ranures de 4 KB.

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

/// Seu del flux de falles reprodudible.
const SEED: u64 = 0x5eed_cafe;
/// Cargament per a la demostració de còpies zero.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Cargament per a l'escriptura al fitxer simulat.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Cargament per a la rebuda gestionada.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nombre de nanosegons per a un mil·lisegon simulat.
const NS_PER_MS: u64 = 1_000_000;
/// Nombre de ranures presentades a la demostració de reducció de pàgines, superant dues pàgines de 4 KB.
const BURST_CNT: usize = 130;

/// Polla `fut` entre passos del bucle, fins a la completació.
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

/// Imprimeix la topologia de 12 CPU i dos nodes, juntament amb una col·locació de nucli.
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

/// Executa un enviament de còpies zero en dos etapes i retorna el mateix bloc de bufó.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Primera fase: el nucli lliura `MORE` i reté el bufó.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Segona fase: `NOTIF` desperta el futur i retorna el mateix bloc de bufó.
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

/// Descarta el futur de còpies zero mentre el nucli encara reté el bufó.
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

  // El futur ja ha desaparegut, però la ranura encara reté el bufó.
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

/// Escriu al fitxer simulat, reserva espai i l'envia en flux al socat simulat.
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

/// Lloga un bufó de rebuda gestionada i tolera l'esgotament injectat.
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

/// Omple diverses pàgines de ranures i a continuació retorna les pàgines lliures a l'assignador.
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
  // Espera que la completació tardana de la pàgina recuperada arribi i sigui descartada.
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

/// Llegeix dos rellotges i avança manualment el temps del controlador.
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

/// Imprimeix els comptadors recollits pel motor de caos.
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

Demostració completa i executable: vegeu [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfícies

### Conductor i plataforma

`MockPlatform` implementa `Platform`: `probe_topo` retorna `MockTopo`, `new_driver` retorna el conductor i el mànec de despert; els tipus associats `Topo`, `Wake` i `Driver` són `MockTopo`, `MockWake` i `MockDriver` respectivament.

`MockDriver` reté l'estat de tot el bucle de proves i només es pot utilitzar al fil que el va crear.

- `new` / `with_chaos`：crea un controlador estable segons `DriverCfg`, o bé amb una configuració explícita de caos; tots dos retornen `Rc<Self>` i `MockWake`. Una geometria de `DriverCfg` invàlida es rebutja amb `InvalidInput` abans no s'hagi registrat cap estat del controlador.
- `tick`: mou la cua temporal a la llista en trànsit i avança un pas; retorna el nombre d'operacions completades en aquest pas.
- `advance_clock` / `now_ns`: avança manualment o llegeix el temps simulat.
- `chaos_stat`: obté una instantània dels comptadors.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: nombre de ranures en trànsit, pàgines de 4 KB, fons de generació i pàgines recuperades acumulades.
- `raw_wait_slot_cnt`：nombre de ranures d'espera de preparació originals; un valor de zero indica que no hi ha cap fuga de ranures.
- `tcp_pair` / `uds_pair`: crea un parell d'endpoints de flux ja connectats.
- `set_direct_io`: tria si s'admet l'obertura sense bufó.
- `take_wake_cnt` / `take_wake_record`: llegeix i posa a zero el registre local de desperts; el segon retorna també el nucli d'origen de l'últim registre al fil propietari mitjançant `wake_from_core`.
- Implementa `Clock`: `now_ns` redirigeix al rellotge simulat.
- Implementa `IoDriver`: `flush_submit` trasllada la cua temporal, `submit_wait` només avança un pas virtual i ignora `timeout`, `reclaim_idle` recull immediatament les pàgines inactives, i `local_wake` retorna un mànec de despertament que apunta a aquest bucle. El mock no pàrqua fils reals: l'estat de xarxa i fitxers pertany al fil propietari, i entre dos passos no hi ha cap font externa que pugui completar operacions; el despertament remot només fa `unpark` al fil propietari, cal un park real per poder-ho observar. Un bloqueig real també trencaria la determinació i impedeix que Miri pugui verificar-ho, per tant la semàntica d'espera requereix que el cridant faci polling de la completació i torni a avançar, i no s'ha d'interpretar com la semàntica bloquejant de `submit_wait` del nucli.
- També implementa `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` i `FsDriver`, i insereix les peticions de fitxers i connectors a la mateixa llista en trànsit.

### Configuració de caos i comptadors

`ChaosCfg` descriu les taxes de falles; els camps percentuals es trunquen a 100 quan es configuren amb els mètodes `with_*`.

- `seed`: llavor del flux aleatori reproducible.
- `reorder_pct`: percentatge de completaments en desordre.
- `short_io_pct`: percentatge de transferències truncades.
- `short_max_len`: nombre màxim de bytes d'una transferència curta.
- `enobufs_pct`: percentatge d'errors d'assignació del búfer gestionat.
- `zc_notif_delay_max`: nombre màxim de ticks de retard abans de la notificació sense còpia; el tipus garanteix que no és zero.
- `stale_cqe_pct`: percentatge de completaments tardans que es deixen.
- `reclaim_every_tick`: cada quants pas es recuperen les pàgines lliures; zero significa desactivat.
- `new`: configuració tranquil·la sense injecció de falles; `Default` és equivalent a `new(0)`.
- `stress`: configuració d'alta intensitat: 40 % de desordre, 35 % de transferències curtes, límit de transferència curta de 64 bytes, 15 % d'esgotament, retard de notificació de 3 pas, 30 % de tardanes i recuperació cada 16 pas.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: solapeja cada camp corresponent.

`ChaosStat` desa comptadors: `submit_cnt` nombre de presentacions, `complete_cnt` nombre de completacions, `reorder_cnt` nombre de desordres, `short_io_cnt` nombre de transferències curtes, `enobufs_cnt` nombre d'esgotaments (compta tant l'esgotament del pool com l'injectat), `zc_more_cnt` nombre de primeres completacions amb `MORE`, `zc_notif_cnt` nombre de completacions de notificació, `cancel_cnt` nombre de tasques en curs descartades, `orphan_drop_cnt` nombre de ranures orfes alliberades (compta tant les ranures orfes alliberades en completar com els punts finals no adoptats alliberats en la desestructuració de qualsevol fil), `stale_cqe_injected_cnt` nombre de completacions tardanes injectades, `stale_cqe_ignored_cnt` nombre de completacions tardanes descartades, `reclaim_page_cnt` nombre de pàgines recuperades.

`is_enobufs` determina si l'error és un esgotament injectat: classificat com a `OutOfMemory` i amb codi de sistema igual a la marca d'injecció `105`. L'valor d'error té zero assignacions; l'esgotament del pool i l'esgotament injectat retornen el mateix error.

### Topologia

`MockTopo` simula 2 nodes d'accés a memòria no coherent; cada node té 2 nuclis de rendiment i 2 nuclis d'eficiència energètica, i cada nucli de rendiment duu 2 germans de superhil, amb un total de 12 processadors lògics.

- `new` / `with_cpu_li` / `Default`: construeix la disposició per defecte o, en cas contrari, la construeix amb la llista de processadors aportada pel cridador.
- `reset_pin`: neteja el registre de fixació al nucli del fil actual.
- `Topology`: `probe` retorna la disposició fixa, `allowed_cpu_li` proporciona la llista de processadors, `pin_current` registra el processador actual i `pin_verify` comprova el registre.

### Despert

`MockWake` és un mànec de despert entre fils i implementa `RemoteWake`.

- `wake` / `wake_from_core`: al fil propietari s'acumulen els comptadors i `wake_from_core` registra també el nucli d'origen; en altres fils, ambdós només criden `Thread::unpark` i no modifiquen el registre.
- Els desperts que arriben després de destruir el conductor no reinicien els elements registrats i el registre local de fil no es reté.
- `MockDriver::take_wake_record` llegeix i posa a zero els comptadors i el nucli d'origen més recent; `take_wake_cnt` només retorna el comptador, però també posa a zero aquest registre.

### Rellotge

`MockClock` és un rellotge monòton que no llegeix l'hora del sistema operatiu.

- `new`: queda parat en el moment zero.
- `now_ns` / `tick_cnt`: nombre actual de nanosegons i nombre de pas executats.
- `advance` / `advance_ns`: avança segons un interval de temps o un nombre de nanosegons, amb suma saturada.
- `step_tick`: avança el nombre de nanosegons indicat i incrementa el comptador de pas en un.
- `Clock::now_ns`: té el mateix nom que el mètode inherent i redirigeix a la mateixa lectura.

### Sistema de fitxers

`MockFs` és la implementació purament de memòria darrere de `FsDriver`: l'arrel és `/`, les rutes es seccionen per `/` i `\` i es resolen `.` i `..`, cada fitxer obert correspon a un mànec i les llistes de directoris s'ordenen per nom. `MockFile` és un mànec numerat que implementa `Debug`.

- En obrir, es comproven `direct`, `create`, `create_new` i `truncate`; el camí parell ha de ser un directori. En crear en mode exclusiu, si el nom ja està ocupat (inclosos els enllaços simbòlics penjats), es retorna `AlreadyExists`, sense seguir enllaços al segment final.
- Obrir només en mode d'apèndix atorga permisos d'escriptura; les escriptures sempre es fan al final del fitxer. Els fitxers nous utilitzen els bits de permisos proporcionats per la crida, sense aplicar la umask de l'amfitrió; tornar a obrir-los no modifica els permisos existents.
- Les lectures i escriptures comproven els permisos segons el mode d'obertura; les escriptures en mode d'apèndix es fan al final del fitxer. Les escriptures no buides amplien el fitxer amb zeros; les escriptures buides retornen zero, sense canviar la longitud ni les marques de temps. `file_alloc` només reserva capacitat; `file_set_len` ajusta la longitud. Les longituds que excedeixen l'espai d'adreces es rebutgen, i un error de reserva retorna manca de memòria.
- Les manetes originals registrades conserven el mode d'obertura i la supervivència de l'inode del moment del registre; només poden ser assumides una vegada, i el tancament posterior a l'assumpció allibera la referència original.
- Les operacions de directoris cobreixen creació, creació recursiva, eliminació de fitxers, eliminació de directoris buids, canvi de nom, sincronització de directori i llistat; l'arrel no es pot eliminar ni canviar de nom, i el canvi de nom no pot moure un directori dins del seu propi arbre.
- Rutes no UTF-8 vàlides, desbordaments de rang a l'espai d'adreces, directoris no buids, etc., es mapegen al corresponent `io::ErrorKind`.

El tipus associat `File` de `FsDriver` és `MockFile`, i els mètodes inclouen `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` i `fs_read_dir`.

`send_file_raw` de `SendFileDriver` llegeix un interval del fitxer simulat i l'escriu a l'endpoint de flux, retornant el nombre real de bytes.

### Pou de búfers i connectors

`MockBufPool` es crea amb `NetDriver::buf_pool_new` i emmagatzema un nombre fix de blocs inicialitzats a zero.

- `total_cap` / `buf_len` / `free_cnt`: nombre total de blocs, bytes per bloc i nombre actual de buits.
- L'obtenció fallida d'un bloc informa `ENOBUFS`, i l'esgotament injectat també conduix al mateix error; `buf_acquire` comparteix el mateix comptador d'injecció amb tots els camins de rebuda gestionada, per tant l'esgotament del pool de rebuda UDP gestionada és visible també al mock.
- `MockManagedBuf` és un bloc llogat: `as_slice` dona el prefix inicialitzat, `cap` dona la capacitat total del bloc, i implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` i `SetLen`; en destruir-se, el bloc es retorna al pou.

`MockSock` és el mànec de socat registrat al controlador. `MockUnboundSock` és el mànec obert pel controlador però encara no entregat al bucle d'esdeveniments; `sock_adopt` verifica el controlador i el fil propietari, un mànec alien informa `Unsupported`; un mànec acceptat però no adoptat, tant si es desestructura en aquest fil com en un altre, escriu el número del punt final a la cua compartida d'alliberament del controlador, que el controlador allibera al pas següent, en conformitat amb el contracte `Send` i de propietat lineal de `UnboundSock`.

Els mètodes de `NetDriver` són `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`; els dos mètodes que assumeixen connectors de la biblioteca estàndard retornen `Unsupported`.

`TcpDriver` substitueix `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`; `tcp_connect_with` primer connecta i després envia el búfer. Les connexions acceptades en una escolta amb comodí utilitzen com a adreça local el destí de la connexió del client; quan s'esgoten els ports temporals, l'enllaç retorna `AddrInUse`. Executar accept en un sòquet de flux sense haver cridat `listen` finalitza amb `InvalidInput`.

`UdpDriver` implementa `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` i `udp_send_gso`; disposa també de les operacions no bloquejants `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` i `try_send_gso`. `udp_recv_meta_from` i les vies per lot informen de les mateixes metadades: `len` no excedeix la capacitat del tampó de rebuda, `truncated` marca que el datagrama ha estat retallat, i la mida dels segments i els bits ECN es conserven tal qual; per defecte, `udp_recv_managed_from` obté blocs mitjançant `buf_acquire` i comparteix l'injecció d'esgotament amb les altres obtingudes gestionades. La càrrega útil segmentada per defecte és de 1472 octets; els ports temporals dels datagrames s'assignen a partir de 50000 i, quan s'agoten, l'encertament retorna `AddrInUse`.

`UdsDriver` cobreix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; la taula d'espera de rutes garanteix que una mateixa ruta només es pugui enllaçar un cop, i la direcció local es representa amb la direcció no especificada.

### Simulació de caos ampliada

- `ExtChaosCfg` i `ExtChaosStat`: injecten respectivament desbordament de subscripcions de directoris (`watch_overflow_pct`), desordre (`watch_reorder_pct`), conflictes de pels per bytes (`lock_conflict_pct`), límit de quota de mànecs UDS (`handle_quota_cap`) i truncament de missatges de control (`cmsg_trunc_pct`).
- Contracte de coberta: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inodes, enllaços durs, enllaços tous, pels de rang, marques de temps i lectura/escriptura vectorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` i `TtyDriver`, tots ells en un nucli únic, sense crides al sistema i compatibles amb les comprovacions estrictes de Miri.
- Manipuladors corresponents: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` retorna el `MockSpawnRecord` d'aquest pid, que registra el programa, els paràmetres, l'entorn, el directori de treball, els manipuladors heretats, els senyals lliurats i l'estat de suspensió.

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
