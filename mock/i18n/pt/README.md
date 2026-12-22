# hio_mock

Backend de caos determinístico do hio, que fornece injeção de falhas reproduzível, sistema de arquivos e rede puramente em memória e um relógio avançado manualmente para um event loop de núcleo único. Ele coloca a submissão, a conclusão, o cancelamento e a reciclagem de operações baseadas em conclusão no mesmo ciclo de teste, permitindo que caminhos como zero-copy, empréstimo de buffers e recuperação de páginas sejam verificados repetidamente sem um kernel real.

## Avaliação de desempenho

${ ./bench.md }

## Características principais

- Injeção de falhas em mononúcleo: todas as operações são enfileiradas no driver da mesma thread, com injeção por semente de conclusões desordenadas, transmissões curtas, esgotamento de buffers administrados e conclusões tardias.
- Tabela de slots paginados: `PagedSlab` acomoda 64 slots em voo em páginas de 4 KB; páginas totalmente vazias são liberadas durante a recolha periódica ou manual conforme um limiar de nível por média móvel exponencial; a recolha eleva o `gen_floor`, e conclusões tardias não atingem slots reutilizados.
- Zero-copy em duas etapas: `tcp_send_zc` recebe primeiro uma conclusão com `MORE`, com o buffer ainda mantido pelo kernel; em seguida, `NOTIF` desperta a tarefa e devolve o mesmo bloco; quando a tarefa é descartada, o token `hio_slab::RawGuard` mantém a propriedade no slot, e só a chegada da notificação a libera.
- Alinhamento de capacidades: `cap()` declara apenas as capacidades realmente implementadas; a rede em memória não tem descritor TLS do kernel, portanto `ktls` é falso.
- Backend puramente em memória：`MockFs` armazena a árvore de diretórios e o conteúdo dos arquivos，`MockNet` conecta pontos de extremidade de fluxo por meio de anéis de bytes，datagramas suportam envio e recebimento em lote、descarregamento segmentado、envio e recebimento em conexões estabelecidas（`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`）、TTL e bits de notificação de congestionamento explícitos。
- Injeção de sinais em estado de memória: `SignalState` usa uma lista livre de slots para manter a monitorização de `MockSignal`; `inject_signal` e `inject_signal_err` latham a entrega e as falhas conforme o bitmap de sinais, sem perda de eventos entre `await` consecutivos, sem chamadas de sistema nem instruções atómicas.
- Relógio manual: `MockClock` não lê o tempo do sistema operacional; o loop de teste o avança por passos, e cada passo avança um milissegundo fixo.
- Semente reproduzível: a mesma semente em `ChaosCfg` gera a mesma sequência de falhas; contadores e variações de slots/páginas podem ser comparados passo a passo.

## Layout de arquivos

| Arquivo                  | Conteúdo                                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportações de módulos; todas as interfaces públicas são importadas da raiz do pacote.                               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` e fluxo aleatório.                              |
| `src/clock.rs`           | `MockClock` e a constante de nanossegundos por milissegundo.                                                         |
| `src/wake.rs`            | `MockWake`, registro de despertar thread-local e numeração do driver.                                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` e a lista livre de slots de sinais.              |
| `src/topo.rs`            | `MockTopo` e layout fixo de 12 processadores.                                                                        |
| `src/fs/`                | `MockFs` árvore de diretórios puramente em memória e handles `MockFile`。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Implementações em memória de `FsExtDriver` e `FsBulkDirDriver`。                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` e `MockUnboundSock`.                                          |
| `src/net_ext.rs`         | Ajustes、inspeção e datagramas de hash do `NetExtDriver`。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Simulação de `ProcSpawnDriver`、`ShmDriver` e `TtyDriver`，além de `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Simulação de `MountWatchDriver`、`WatchDriver` e `UdsHandlePassDriver`。 |
| `src/ext.rs`             | `ExtChaosCfg`、`ExtChaosStat` e contadores de injeção de falhas estendidas。                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, fila de operações e tarefas assíncronas de vários tipos.                        |
| `examples/mock_chaos.rs` | Demonstração completa: topologia, zero-copy, cancelamento, arquivos, buffers alugados, recolha de páginas e relógio. |

## Uso e interfaces

```rust
//! Dirige o backend de caos determinístico em uma única thread: sonda a topologia simulada e envia com zero-copy em duas etapas,
//! cancela o future enquanto o kernel ainda mantém o buffer e transmite o arquivo simulado em streaming para o socket simulado,
//! aluga um buffer de recepção gerenciado e encolhe páginas de slot de 4 KB.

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

/// Semente do fluxo de falhas reproduzível.
const SEED: u64 = 0x5eed_cafe;
/// Carga útil da demonstração de zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Carga útil gravada no arquivo simulado.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Carga útil enviada para a recepção gerenciada.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Número de nanossegundos em um milissegundo simulado.
const NS_PER_MS: u64 = 1_000_000;
/// Número de slots submetidos na demonstração de encolhimento de páginas, excedendo duas páginas de 4 KB.
const BURST_CNT: usize = 130;

/// Faz polling de `fut` entre os passos do loop até que ele seja concluído.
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

/// Imprime a topologia de 12 CPUs, dois nós e uma colocação de núcleo.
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

/// Executa um envio zero-copy em duas etapas e devolve o mesmo buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Primeira etapa: o kernel entrega `MORE` e mantém o buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Segunda etapa: `NOTIF` desperta o future e devolve o mesmo buffer.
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

/// Descarta o future de zero-copy enquanto o kernel ainda mantém o buffer.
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

  // O future já desapareceu, mas o slot ainda mantém o buffer.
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

/// Grava no arquivo simulado, reserva espaço e o transmite em streaming para o socket simulado.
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

/// Aluga um buffer de recepção gerenciado e tolera a exaustão injetada.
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

/// Preenche várias páginas de slot e devolve as páginas livres ao alocador.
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
  // Aguarda que a conclusão tardia da página recuperada chegue e seja descartada.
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

/// Lê dois relógios e avança manualmente o tempo do driver.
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

/// Imprime os contadores coletados pelo mecanismo de caos.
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

Para demonstração completa e executável，veja [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)。

## Interfaces

### Driver e plataforma

`MockPlatform` implementa `Platform`: `probe_topo` retorna `MockTopo`, `new_driver` retorna o driver e o handle de despertar; os tipos associados `Topo`, `Wake` e `Driver` são respectivamente `MockTopo`, `MockWake` e `MockDriver`.

`MockDriver` detém o estado de todo o loop de teste; só pode ser usado na thread que o criou.

- `new` / `with_chaos`: cria um driver tranquilo com base em `DriverCfg`, ou com uma configuração explícita de caos; ambos retornam `Rc<Self>` e `MockWake`. Geometria inválida em `DriverCfg` é rejeitada como `InvalidInput` antes de qualquer estado de driver ser registrado.
- `tick`: envia a fila de estagiamento para a lista em voo e avança um passo; retorna o número de operações concluídas nesse passo.
- `advance_clock` / `now_ns`: avança manualmente ou lê o tempo simulado.
- `chaos_stat`: obtém um snapshot dos contadores.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: slots em voo, páginas de 4 KB, piso de geração e total de páginas recolhidas.
- `raw_wait_slot_cnt`: número de slots de espera de prontidão originais; zero indica que não há vazamento de slots.
- `tcp_pair` / `uds_pair`: cria um par de pontos extremos de stream conectados.
- `set_direct_io`: escolhe se aceita aberturas sem buffering.
- `take_wake_cnt` / `take_wake_record`: lê e zera o registro local de despertar; o segundo também retorna o núcleo de origem mais recente registrado por `wake_from_core` na thread proprietária.
- Implementa `Clock`: `now_ns` faz forwarding para o relógio simulado.
- Implementa `IoDriver`: `flush_submit` move a fila de staging, `submit_wait` avança apenas um passo virtual e ignora `timeout`, `reclaim_idle` recupera imediatamente páginas ociosas e `local_wake` retorna um handle de despertar que aponta para este loop. O mock não faz park de threads reais: o estado de rede e de arquivos pertence à thread proprietária, e não há fonte externa capaz de concluir operações entre dois passos; um despertar remoto só faz `unpark` da thread proprietária, sendo necessário um `park` real para observá-lo. Bloqueio real também quebraria o determinismo e impediria o Miri de verificar, portanto, a semântica de espera exige que o chamador faça polling da conclusão e avance novamente, e não deve ser entendida como a semântica de bloqueio do `submit_wait` do kernel.
- Implementa também `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` e `FsDriver`, enfileirando pedidos de arquivos e sockets na mesma lista em voo.

### Configuração de caos e contadores

`ChaosCfg` descreve as taxas de falha; campos percentuais, ao serem configurados via métodos `with_*`, são truncados em 100.

- `seed`: semente do fluxo aleatório reproduzível.
- `reorder_pct`: percentual de conclusões desordenadas.
- `short_io_pct`: percentual de transmissões truncadas.
- `short_max_len`: número máximo de bytes para transmissão curta.
- `enobufs_pct`: percentual de falha de alocação de buffers administrados.
- `zc_notif_delay_max`：número máximo de ticks de atraso antes da notificação de cópia zero，tipo garante valor não nulo。
- `stale_cqe_pct`: percentual de conclusões tardias deixadas.
- `reclaim_every_tick`: a cada quantos tics recolher páginas ociosas; zero desativa.
- `new`: configuração calma, sem injeção de falhas; `Default` equivale a `new(0)`.
- `stress`: configuração de alta intensidade — 40 % de desordem, 35 % de transmissão curta, limite de 64 bytes, 15 % de esgotamento, 3 tics de atraso de notificação, 30 % de tardias, recolha a cada 16 tics.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sobrescrevem o campo correspondente, um a um.

`ChaosStat` armazena contadores: `submit_cnt` número de submissões, `complete_cnt` número de conclusões, `reorder_cnt` número de reordenações, `short_io_cnt` número de transferências curtas, `enobufs_cnt` número de exaustões (exaustão do pool e exaustão injetada são contabilizadas), `zc_more_cnt` número de primeiras conclusões com `MORE`, `zc_notif_cnt` número de conclusões de notificação, `cancel_cnt` número de tarefas em andamento descartadas, `orphan_drop_cnt` número de slots órfãos liberados (slots órfãos liberados na conclusão e endpoints não adotados liberados na destruição por qualquer thread são contabilizados), `stale_cqe_injected_cnt` número de conclusões tardias injetadas, `stale_cqe_ignored_cnt` número de conclusões tardias descartadas, `reclaim_page_cnt` número de páginas recuperadas.

`is_enobufs` determina se o erro é uma exaustão injetada: classificado como `OutOfMemory` e com código de sistema igual ao marcador de injeção `105`. O valor de erro tem alocação zero; exaustão do pool e exaustão injetada retornam o mesmo erro.

### Topologia

`MockTopo` simula 2 nós de acesso de memória não uniforme, cada um com 2 núcleos de desempenho e 2 núcleos de eficiência, cada núcleo de desempenho com 2 irmãos de hyperthreading, totalizando 12 processadores lógicos.

- `new` / `with_cpu_li` / `Default`: constrói o layout padrão, ou conforme a lista de processadores fornecida pelo chamador.
- `reset_pin`: limpa o registro de fixação de núcleo da thread atual.
- `Topology`: `probe` retorna o layout fixo, `allowed_cpu_li` fornece a lista de processadores, `pin_current` registra o processador atual, `pin_verify` confere o registro.

### Despertar

`MockWake` é um handle de despertar entre threads; implementa `RemoteWake`.

- `wake` / `wake_from_core`: na thread proprietária, incrementam o contador; `wake_from_core` também registra o núcleo de origem; em outras threads, ambos apenas chamam `Thread::unpark`, sem alterar o registro.
- Despertares que chegam após a destruição do driver não recriam itens registrados; o registro thread-local não fica retido.
- `MockDriver::take_wake_record` lê e zera o contador e o núcleo de origem mais recente; `take_wake_cnt` retorna apenas o contador, mas também zera esse registro.

### Relógio

`MockClock` é um relógio monótono que não lê o tempo do sistema operacional.

- `new`: fica parado no instante zero.
- `now_ns` / `tick_cnt`: nanossegundos atuais e número de passos executados.
- `advance` / `advance_ns`: avança por intervalo de tempo ou por nanossegundos, com adição saturada.
- `step_tick`: avança os nanossegundos indicados e incrementa o contador de passos.
- `Clock::now_ns`: mesmo nome que o método intrínseco; faz forwarding para a mesma leitura.

### Sistema de arquivos

`MockFs` é a implementação puramente em memória por trás de `FsDriver`: o diretório raiz é `/`, caminhos são divididos por `/` e `\` e resolvidos eliminando `.` e `..`, cada arquivo aberto corresponde a um handle, e listagens de diretórios são ordenadas por nome. `MockFile` é um handle com número; implementa `Debug`.

- Ao abrir, verifica `direct`, `create`, `create_new` e `truncate`; o caminho pai deve ser um diretório. A criação exclusiva retorna `AlreadyExists` ao encontrar um nome já ocupado (incluindo links simbólicos órfãos), sem seguir o link na última seção.
- Abrir apenas para anexar já concede permissão de escrita, e as gravações sempre ocorrem no final do arquivo. Arquivos novos usam os bits de permissão fornecidos pelo chamador, sem aplicar o umask do host; reabrir não altera as permissões existentes.
- Leituras e escritas verificam as permissões conforme o modo de abertura; escritas com anexação ocorrem no final do arquivo. Escritas não vazias expandem o arquivo com zeros; escritas vazias retornam zero, sem alterar o comprimento nem o timestamp. `file_alloc` apenas reserva espaço; `file_set_len` ajusta o comprimento. Comprimentos que excedem o espaço de endereçamento são rejeitados, e falhas na reserva retornam falta de memória.
- Os handles brutos registrados mantêm o modo de abertura e a existência do inode do momento do registro, podendo ser assumidos apenas uma vez. O fechamento após a assunção libera a referência original.
- Operações de diretório cobrem criação, criação recursiva, exclusão de arquivo, exclusão de diretório vazio, renomeação, sincronização de diretório e listagem; o diretório raiz não pode ser excluído nem renomeado; renomeação não pode mover um diretório para dentro de sua própria subárvore.
- Caminhos que não são UTF-8 válido, endereços fora do espaço de endereçamento, diretórios não vazios, entre outros, são mapeados para o `io::ErrorKind` correspondente.

O tipo associado `File` de `FsDriver` é `MockFile`, e os métodos incluem `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`: `send_file_raw` lê o intervalo indicado de um arquivo simulado e o escreve no ponto extremo de stream, retornando o número real de bytes.

### Pool de buffers e sockets

`MockBufPool` é criado por `NetDriver::buf_pool_new` e armazena uma quantidade fixa de blocos zerados.

- `total_cap` / `buf_len` / `free_cnt`: total de blocos, bytes por bloco e quantidade atual livre.
- A falha ao obter um bloco reporta `ENOBUFS`, e a exaustão injetada também leva ao mesmo erro; `buf_acquire` compartilha o mesmo contador de injeção com cada caminho de recepção gerenciada, portanto a exaustão do pool no recebimento gerenciado de UDP também é visível no mock.
- `MockManagedBuf` é um bloco alugado: `as_slice` fornece o prefixo inicializado, `cap` fornece a capacidade total do bloco; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` e `SetLen`; na destruição, devolve o bloco ao pool.

`MockSock` é um handle de socket registrado no driver. `MockUnboundSock` é um handle aberto pelo driver, mas ainda não entregue ao event loop; `sock_adopt` verifica o driver e a thread proprietária, e handles estrangeiros reportam `Unsupported`; handles aceitos, mas não adotados, ao serem destruídos nesta ou em outra thread, gravam o número do endpoint na fila de liberação compartilhada do driver, que o driver libera no passo seguinte, em conformidade com o contrato de `Send` e de posse linear de `UnboundSock`.

Os métodos de `NetDriver` incluem `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`; os dois métodos de assumir sockets da biblioteca padrão retornam `Unsupported`.

`TcpDriver` sobrepõe `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`; `tcp_connect_with` se conecta primeiro e depois envia o buffer. Conexões aceitas em escutas com curinga usam o destino do dial do cliente como endereço local; quando as portas temporárias se esgotam, o bind retorna `AddrInUse`. Executar accept em um socket de fluxo sem ter chamado `listen` completa com `InvalidInput`.

`UdpDriver` cobre `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`、`udp_recv_from`、`udp_recv_connected`、`udp_recv_meta_from`、`udp_recv_batch`、`udp_send_to`、`udp_send_connected`、`udp_send_batch` e `udp_send_gso`，além de operações não bloqueantes `try_recv_from`、`try_recv_connected`、`try_send_to`、`try_send_connected`、`try_recv_batch`、`try_send_batch` e `try_send_gso`。`udp_recv_meta_from` e o caminho em lote reportam os mesmos metadados：`len` não excede a capacidade do buffer de recebimento，`truncated` marca datagrama truncado，tamanho de segmento e bits ECN mantidos inalterados；`udp_recv_managed_from` padrão obtém blocos via `buf_acquire`，compartilhando injeção de esgotamento com outros blocos gerenciados。Carga segmentada padrão de 1472 bytes，portas temporárias de datagramas alocadas a partir de 50000，esgotamento retorna `AddrInUse` no bind。

`UdsDriver` cobre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; a tabela de escuta por caminho garante que o mesmo caminho só possa ser vinculado uma vez; o endereço local usa o endereço não especificado.

### Extensão da simulação de caos

- `ExtChaosCfg` e `ExtChaosStat`: injeção, respectivamente, de estouro da monitorização de diretórios (`watch_overflow_pct`), desordem (`watch_reorder_pct`), conflito de lock de bytes (`lock_conflict_pct`), limite de quota de handles UDS (`handle_quota_cap`) e truncamento de mensagens de controle (`cmsg_trunc_pct`).
- Contratos de cobertura: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, links duros, links simbólicos, locks por intervalo, timestamps e leitura/escrita vetorial), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` e `TtyDriver`, todos mantendo single-core sem chamadas de sistema e compatíveis com as verificações estritas do Miri.
- Handles correspondentes：`MockDirWatch`、`MockMountWatch`、`MockShm`、`MockSignal`、`MockRawGuard`；`MockDriver::proc_record` retorna o `MockSpawnRecord` desse PID，registrando programa、argumentos、ambiente、diretório de trabalho、handles herdados、sinais entregues e estado de suspensão。

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
