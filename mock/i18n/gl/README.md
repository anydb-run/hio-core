# hio_mock

O backend de caos determinístico de hio, que fornece inxección de fallos reproducible, sistema de ficheiros e rede puramente en memoria, e un reloxo avanzado manualmente para o bucle de eventos de un só núcleo. Coloca a presentación, finalización, cancelación e recuperación de operacións de tipo finalización no mesmo bucle de proba, permitindo verificar repetidamente os camiños de copia cero, prestamo de búfer e recuperación de páxinas sen un núcleo real.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- Inxección de fallos de núcleo único: todas as operacións colanse na cola do conductor da mesma liña, e inxectanse completacións desordenadas, transmisións curtas, esgotamento de búfers xestionados e completacións tardías segundo a semente.
- Táboa de ranuras por páxinas: `PagedSlab` aloa 64 ranuras en tránsito en páxinas de 4KB; as páxinas totalmente baleiras libéranse na recollida periódica ou manual segundo un nivel medio por media móbil exponencial; a recollida fai subir o `gen_floor`, de modo que as completacións tardías non impactan nas ranuras reutilizadas.
- Copia cero en dúas fases: `tcp_send_zc` recibe primeiro unha finalización con `MORE`, o búfer segue a estar retido polo núcleo, e despois `NOTIF` esperta a tarefa e devolve o mesmo bloque; cando a tarefa se descarta, o token `hio_slab::RawGuard` deixa a propiedade na ranura, e só se libera cando chega a notificación.
- Alinhamento de capacidade: `cap()` só declara as capacidades da implementación real; a rede en memoria non ten descritores TLS do núcleo, polo que `ktls` é falso.
- Backend puramente en memoria: `MockFs` almacena a árbore de directorios e o contido dos ficheiros; `MockNet` conecta os puntos finais de fluxo mediante un anel de bytes. Os datagramas admiten envío e recepción por lotes, descarga segmentada, envío e recepción con conexión establecida (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL e bits explícitos de notificación de congestión.
- Inxección de sinais en memoria: `SignalState` mantén a monitorización de `MockSignal` mediante unha lista libre de slots; `inject_signal` e `inject_signal_err` retén a entrega e os fallos segundo o mapa de bits de sinais; sen perda de eventos entre `await` consecutivos, sen necesidade de chamadas de sistema nin instrucións atómicas.
- Reloxo manual: `MockClock` non le o tempo do sistema operativo; o bucle de proba avántao por pasos, e cada paso do conductor avanza un milisegundo fixo.
- Reprodución por semente: a mesma semente de `ChaosCfg` produce a mesma secuencia de fallos; os contadores e o cambio de páxinas de ranuras pódense comparar pasadas a pasada.

## Disposición dos ficheiros

| Ficheiro                 | Conteúdo                                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportacións de módulos; todas as interfaces públicas impórtanse da raíz do paquete.                                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` e fluxo aleatorio.                              |
| `src/clock.rs`           | `MockClock` e a constante de nanosegundos por milisegundo.                                                             |
| `src/wake.rs`            | `MockWake`, rexistro de despertares a nivel de liña e identificación do conductor.                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` e lista libre de slots de sinais.                                |
| `src/topo.rs`            | `MockTopo` e o disposición fixo de 12 procesadores.                                                                    |
| `src/fs/`                | `MockFs`: árbore de directorios puramente en memoria e identificadores `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Implementación en memoria de `FsExtDriver` e `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` e `MockUnboundSock`.                                            |
| `src/net_ext.rs`         | Axuste, inspección e dispersión de datagramas de `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Simulación de `ProcSpawnDriver`, `ShmDriver` e `TtyDriver`, así como de `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Simulación de `MountWatchDriver`, `WatchDriver` e `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` e contadores de inxección de fallos estendidos.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, filas de operacións e tarefas asíncronas de varios tipos.                        |
| `examples/mock_chaos.rs` | Demostración completa: topoloxía, copia nula, cancelación, ficheiros, búfers prestados, recollida de páxinas e reloxo. |

## Uso e interfaces

```rust
//! Impulsar o backend de caos determinístico nun só fío: sondear a topoloxía simulada, usar envío de copia cero en dúas fases,
//! cancelar o futuro mentres o núcleo aínda retén o búfer, enviar un fluxo de ficheiro simulado a un socket simulado,
//! alugar búferes de recepción xestionados e contraer páxinas de ranura de 4 KB.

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

/// Semente para o fluxo de fallos reproducible.
const SEED: u64 = 0x5eed_cafe;
/// Carga para a demostración de copia cero.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Carga para escribir nun ficheiro simulado.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Carga para envío a recepción xestionada.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanosegundos dun milisegundo simulado.
const NS_PER_MS: u64 = 1_000_000;
/// Número de ranuras presentadas na demostración de contracción de páxinas, máis de dúas páxinas de 4 KB.
const BURST_CNT: usize = 130;

/// Polling de `fut` entre pasos do bucle ata a súa finalización.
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

/// Imprimir a topoloxía de 12 CPUs, dous nodos e unha colocación de núcleo.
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

/// Executar un envío de copia cero en dúas fases e devolver o mesmo búfer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Primeira fase: o núcleo entrega `MORE` e retén o búfer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Segunda fase: `NOTIF` esperta o futuro e devolve o mesmo búfer.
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

/// Descartar o futuro de copia cero mentres o núcleo aínda retén o búfer.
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

  // O futuro xa desapareceu, pero a ranura aínda retén o búfer.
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

/// Escribir nun ficheiro simulado, reservar espazo e envialo en fluxo a un socket simulado.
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

/// Alugar un búfer de recepción xestionado e tolerar o esgotamento inxectado.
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

/// Enchergar varias páxinas de ranura e despois devolver as páxinas libres ao asignador.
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
  // Esperar que a finalización tardía da páxina recuperada chegue e se descarte.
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

/// Ler dous reloxos e avanzar manualmente o tempo do condutor.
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

/// Imprimir os contadores recollidos polo motor de caos.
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

Para unha demostración completa e executábel, véxase [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfaces

### Conductor e plataforma

`MockPlatform` implementa `Platform`: `probe_topo` devolve `MockTopo`, `new_driver` devolve o conductor e a manexa de despertar; os tipos asociados `Topo`, `Wake` e `Driver` son `MockTopo`, `MockWake` e `MockDriver`.

`MockDriver` retén o estado completo do bucle de proba; só se pode usar na liña que o creou.

- `new` / `with_chaos`: crea un controlador tranquilo segundo `DriverCfg`, ou inclúe unha configuración explícita de caos; ambos devolven `Rc<Self>` e `MockWake`. Unha xeometría inválida de `DriverCfg` rexeítase con `InvalidInput` antes de rexistrar calquera estado do controlador.
- `tick`: transfíre a cola de pendentes á lista de en tránsito e avanza un paso; devolve o número de operacións completadas nese paso.
- `advance_clock` / `now_ns`: avanza manualmente ou le o tempo simulado.
- `chaos_stat`: recupera unha instantánea dos contadores.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: número de ranuras en tránsito, número de páxinas de 4KB, comezo da xeración e páxinas recollidas acumuladas.
- `raw_wait_slot_cnt`: número orixinal de prazas de espera de preparación; se é cero, indica que non hai fugas de prazas.
- `tcp_pair` / `uds_pair`: crea unha parella de extremos de fluxo conectados.
- `set_direct_io`: escoller se se acepta abrir sen búfer.
- `take_wake_cnt` / `take_wake_record`: leen e pogen a cero o rexistro local de despertares; o segundo devolve tamén o núcleo orixe máis recente rexistrado mediante `wake_from_core` na liña propietaria.
- Implementa `Clock`: `now_ns` reenvía ao reloxo simulado.
- Implementar `IoDriver`: `flush_submit` move a fila de espera, `submit_wait` só avanza un paso virtual e ignora `timeout`, `reclaim_idle` recupera páxinas ociosas inmediatamente, `local_wake` devolve un identificador de espertamento apuntando a este bucle. O mock non parquea fíos reais: os estados de rede e ficheiro pertencen ao fío propietario, e non hai fontes externas que poidan completar operacións entre dous pasos; un espertamento a lonxe só fai `unpark` ao fío propietario, e obsérvase só cando hai un `park` real. Un bloqueo real tamén rompería a determinación e impidiría que Miri o comprobese, polo que a semántica de espera require que o chamador polline a finalización e volva avanzar, e non se debe entender como a semántica de bloqueo de `submit_wait` do núcleo.
- Implementa tamén `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` e `FsDriver`, colando as peticións de ficheiros e sockets na mesma lista de en tránsito.

### Configuración de caos e contadores

`ChaosCfg` describe as taxas de fallo; os campos porcentuais trábanse a 100 cando se configuran mediante os métodos `with_*`.

- `seed`: semente do fluxo aleatorio reproducíbel.
- `reorder_pct`: porcentaxe de completacións desordenadas.
- `short_io_pct`: porcentaxe de transmisións truncadas.
- `short_max_len`: número máximo de bytes nunha transmisión curta.
- `enobufs_pct`: porcentaxe de fallos de asignación de búfers xestionados.
- `zc_notif_delay_max`: número máximo de intervalos de atraso antes da notificación de copia cero; o tipo garante que sexa distinto de cero.
- `stale_cqe_pct`: porcentaxe de completacións tardías que se inxectan.
- `reclaim_every_tick`: cada cantos pasos se recollen páxinas baleiras; cero significa desactivado.
- `new`: configuración en calma sen inxección de fallos; `Default` equivale a `new(0)`.
- `stress`: configuración de alta intensidade: 40 % de desorden, 35 % de transmisións curtas, tope de 64 bytes, 15 % de esgotamento, 3 pasos de retardo de notificación, 30 % de tardías, recollida cada 16 pasos.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sobrescriben individualmente cada campo correspondente.

`ChaosStat` garda os contadores: `submit_cnt` número de presentacións, `complete_cnt` número de finalizacións, `reorder_cnt` número de reordenacións, `short_io_cnt` número de transferencias curtas, `enobufs_cnt` número de esgotamentos (tantos do esgotamento da piscina como do esgotamento inxectado), `zc_more_cnt` número de primeiras finalizacións con `MORE`, `zc_notif_cnt` número de finalizacións por notificación, `cancel_cnt` número de tarefas en curso descartadas, `orphan_drop_cnt` número de ranuras orfas liberadas (tantas as liberadas ao finalizar como as endpoints non adoptadas liberadas ao destruír en calquera fío), `stale_cqe_injected_cnt` número de finalizacións tardías inxectadas, `stale_cqe_ignored_cnt` número de finalizacións tardías descartadas, `reclaim_page_cnt` número de páxinas recuperadas.

`is_enobufs` determina se un erro é un esgotamento inxectado: clasifícase como `OutOfMemory`, e o código do sistema é igual á marca de inxección `105`. O valor de erro sen asignación, o esgotamento da piscina e o esgotamento inxectado devolven o mesmo erro.

### Topoloxía

`MockTopo` simula 2 nós de acceso a memoria non uniforme, cada un con 2 núcleos de rendemento e 2 de eficiencia enerxética; cada núcleo de rendemento ten 2 irmáns de hiperfío, para un total de 12 procesadores lóxicos.

- `new` / `with_cpu_li` / `Default`: constrúe o disposición predeterminado ou segundo a lista de procesadores que forneza o chamador.
- `reset_pin`: borra o rexistro de anclaxe da liña actual.
- `Topology`: `probe` devolve o disposición fixo, `allowed_cpu_li` dá a lista de procesadores, `pin_current` rexistra o procesador actual, `pin_verify` verifica o rexistro.

### Despertares

`MockWake` é unha manexa de despertar entre liñas e implementa `RemoteWake`.

- `wake` / `wake_from_core`: na liña propietaria incrementan o contador; `wake_from_core` rexistra tamén o núcleo orixe; noutras liñas, ambas chaman só a `Thread::unpark` sen modificar a táboa de rexistro.
- Os despertares que chegan tras a destrución do conductor non reconstrúen a entrada de rexistro; a táboa local de liña non se retén.
- `MockDriver::take_wake_record` le e pon a cero o contador e o núcleo orixe máis recente; `take_wake_cnt` devolve só o contador, tamén poñéndoo a cero.

### Reloxo

`MockClock` é un reloxo monotónico que non le o tempo do sistema operativo.

- `new`: queda no instante cero.
- `now_ns` / `tick_cnt`: nanosegundos actuais e pasos executados.
- `advance` / `advance_ns`: avanza por intervalos ou nanosegundos, con suma saturante.
- `step_tick`: avanza os nanosegundos indicados e suma un paso.
- `Clock::now_ns`: mesmo nome que o método inxerente; reenvía á mesma lectura.

### Sistema de ficheiros

`MockFs` é a implementación en memoria pura por detrás de `FsDriver`: o directorio raíz é `/`, as rutas divídense por `/` e `\` e resólvense `.` e `..`, cada ficheiro aberto ten unha manexa, e a listaxe de directorios ordenase por nome. `MockFile` é unha manexa con número que implementa `Debug`.

- Ao abrir, compróbase `direct`, `create`, `create_new` e `truncate`; a ruta pai debe ser un directorio. Se unha creación exclusiva atopa un nome xa ocupado (incluídos os enlaces simbólicos pendentes), devolve `AlreadyExists` e non segue enlaces no último compoñente.
- Abrir unicamente para engadir outorga permisos de escritura; as escrituras sempre se sitúan ao final do ficheiro. Os ficheiros novos empregan os bits de permiso que pasa a chamada, sen aplicar a umask do anfitrión; reabrir non modifica os permisos existentes.
- As lecturas e escrituras compróbanse segundo o modo de apertura; as escrituras de engadido sitúanse ao final do ficheiro; as escrituras non baleiras estenden o ficheiro a cero; as escrituras baleiras devolven cero sen cambiar a lonxitude nin a marca temporal; `file_alloc` só reserva capacidade; `file_set_len` axusta a lonxitude; as lonxitudes que exceden o espazo de enderezamento rexeítanse, e un fallo na reserva devolve falta de memoria.
- Os identificadores orixinais rexistrados conservan o modo de apertura e a supervivencia do inode do momento do rexistro; só poden ser asumidos unha vez, e o peche posterior á asunción libera a referencia orixinal.
- As operacións de directorio cubren creación, creación recursiva, borrado de ficheiro, borrado de directorio baleiro, renomado, sincronización de directorio e listaxe; o directorio raíz non se pode borrar nin renomar, e o renomado non pode mover un directorio dentro da súa propia árbore.
- Rutas non UTF-8 válidas, desbordes no espazo de enderezamento e directorios non baleiros mapeanase aos `io::ErrorKind` correspondentes.

O tipo asociado `File` de `FsDriver` é `MockFile`; os métodos inclúen `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` de `SendFileDriver` le a parte indicada dun ficheiro simulado e escríbena nun extremo de fluxo, devolvendo o número real de bytes.

### Pool de búfers e sockets

`MockBufPool` créase mediante `NetDriver::buf_pool_new` e garda un número fixo de fragmentos inicializados a cero.

- `total_cap` / `buf_len` / `free_cnt`: número total de fragmentos, bytes por fragmento e libres no momento.
- Un fallo ao adquirir un bloque informa `ENOBUFS`, tamén o esgotamento inxectado chega ao mesmo erro; `buf_acquire` comparte o mesmo contador de inxección coas rutas de recepción xestionada, polo que o esgotamento da piscina para paquetes UDP recibidos en modo xestionado tamén é visible no mock.
- `MockManagedBuf` é un fragmento prestado: `as_slice` dá o prefío inicializado, `cap` dá a capacidade total; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` e `SetLen`; na destrución, devolve o fragmento ao pool.

`MockSock` é un identificador de socket rexistrado no condutor. `MockUnboundSock` é un identificador aberto polo condutor pero aínda non entregado ao bucle de eventos; `sock_adopt` verifica o condutor e o fío propietario, e un identificador estranxero informa `Unsupported`; un identificador aceptado pero non adoptado, sexa destruído neste fío noutro, escribe o número de punto extremo na fila de liberación compartida do condutor, que o condutor libera no seguinte paso, en conformidade co contrato de `Send` e propiedade lineal de `UnboundSock`.

Os métodos de `NetDriver` son `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`; os dous métodos de adopción desde sockets da biblioteca estándar devolven `Unsupported`.

`TcpDriver` sobreescribe `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`; `tcp_connect_with` conecta primeiro e despois envía o búfer. As conexións aceptadas mediante unha escucha comodín empregan como dirección local o destino da chamada do cliente; cando se esgotan os portos temporais, a vinculación devolve `AddrInUse`. Executar `accept` nun socket de fluxo no que non se chamou a `listen` completa a operación con `InvalidInput`.

`UdpDriver` sobreescribe `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` e `udp_send_gso`; ademais, dispón das versións non bloqueantes `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` e `try_send_gso`. `udp_recv_meta_from` e as rutas por lotes informan dos mesmos metadatos: `len` non supera a capacidade do búfer de recepción, `truncated` indica que o datagrama foi recortado, e o tamaño dos segmentos e os bits ECN consérvanse tal cal. Por defecto, `udp_recv_managed_from` obtén bloques mediante `buf_acquire` e comparte con outras obtencións xestionadas o esgotamento inxectado. A carga útil segmentada por defecto é de 1472 bytes; os portos temporais dos datagramas asignanse a partir de 50000 e, cando se esgotan, a vinculación rexistra `AddrInUse`.

`UdsDriver` cubre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; a táboa de escucha por ruta garante que unha mesma ruta só se pode ligar unha vez; a dirección local represéntase coa dirección non especificada.

### Simulación de caos extendida

- `ExtChaosCfg` e `ExtChaosStat`: inxección respectivamente de desbordamento na monitorización de directorios (`watch_overflow_pct`), desorde (`watch_reorder_pct`), conflictos de bloqueo de bytes (`lock_conflict_pct`), límite de cota de manexos UDS (`handle_quota_cap`) e truncamento de mensaxes de control (`cmsg_trunc_pct`).
- Contratos cubertos: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, enlaces duros, enlaces moi, bloqueos por rango, marcas temporais e lectura/escritura vectorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` e `TtyDriver`, todos mantendo mononúcleo sen chamadas de sistema e adaptados ás comprobacións estritas de Miri.
- Identificadores correspondentes: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` devolve o `MockSpawnRecord` correspondente a ese pid, que rexistra o programa, os parámetros, o contorno, o directorio de traballo, os identificadores herdados, os sinais entregados e o estado de suspensión.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
