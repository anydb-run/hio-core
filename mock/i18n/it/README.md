# hio_mock

Il backend deterministico di caos di hio offre, per un event loop a singolo core, fault injection riproducibile, un filesystem e una rete puramente in memoria, e un orologio avanzato manualmente. Colloca la sottomissione, il completamento, la cancellazione e il reclamo delle operazioni completion-based nello stesso ciclo di test, così che percorsi come zero-copy, prestito di buffer e reclamo delle pagine possano essere verificati ripetutamente senza un kernel reale.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Iniezione di guasti a nucleo singolo: tutte le operazioni vengono accodate sul driver della stessa thread; in base al seed vengono iniettati completamenti fuori sequenza, trasferimenti abbreviati, esaurimento del buffer gestito e completamenti tardivi.
- Tabella slot a pagine: `PagedSlab` contiene 64 slot in-flight in pagine da 4 KB; le pagine completamente vuote vengono liberate durante la reclamation periodica o manuale, in base a un livello di guardia a media mobile esponenziale; la reclamation alza `gen_floor`, quindi i completamenti tardivi non colpiranno slot riutilizzati.
- Zero-copy in due fasi: `tcp_send_zc` riceve prima un completamento con `MORE`, il buffer è ancora posseduto dal kernel, poi `NOTIF` risveglia il task e restituisce lo stesso blocco; quando il task viene scartato, il token `hio_slab::RawGuard` lascia la proprietà nello slot e la rilascia solo all'arrivo della notifica.
- Allineamento delle capacità: `cap()` dichiara solo le capacità dell'implementazione reale; la rete in memoria non ha descrittori TLS del kernel, quindi `ktls` è falso.
- Backend puramente in memoria: `MockFs` conserva l'albero dei directory e il contenuto dei file, `MockNet` collega gli endpoint di flusso tramite anelli di byte; i datagrammi supportano invio/ricezione in batch, offloading della segmentazione, invio/ricezione su socket connessi (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL e bit di notifica esplicita di congestione.
- Iniezione di segnali in memoria: `SignalState` mantiene il monitoraggio di `MockSignal` tramite una free list di slot; `inject_signal` e `inject_signal_err` effettuano la consegna in latch e la segnalazione di fault in base alla maschera di bit del segnale; nessun evento va perso tra `await` consecutivi, senza chiamate di sistema né istruzioni atomiche.
- Orologio manuale: `MockClock` non legge l'ora del sistema operativo; viene avanzato a passi dal loop di test e il driver avanza di esattamente un millisecondo a ogni passo.
- Riproducibilità per seed: lo stesso seed di `ChaosCfg` genera la medesima sequenza di guasti; contatori e variazioni di slot e pagine sono confrontabili passo dopo passo.

## Layout dei file

| File                     | Contenuto                                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Esportazioni dei moduli; tutte le interfacce pubbliche sono importate dalla radice del crate.                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` e flusso casuale.                              |
| `src/clock.rs`           | `MockClock` e costante in nanosecondi per millisecondo.                                                                  |
| `src/wake.rs`            | `MockWake`, registro di wake thread-local e identificativo del driver.                                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` e free list dei slot del segnale.                                |
| `src/topo.rs`            | `MockTopo` e layout fisso a 12 processori.                                                                               |
| `src/fs/`                | Albero dei directory puramente in memoria di `MockFs` e handle di `MockFile`.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Implementazioni in memoria di `FsExtDriver` e `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` e `MockUnboundSock`.                                              |
| `src/net_ext.rs`         | Tuning, probing e datagrammi con hash di `NetExtDriver`.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Simulazioni di `ProcSpawnDriver`, `ShmDriver` e `TtyDriver`, nonché `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Simulazioni di `MountWatchDriver`, `WatchDriver` e `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` e contatori di iniezione di guasti estesa.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, coda di operazioni e vari task asincroni.                        |
| `examples/mock_chaos.rs` | Dimostrazione completa: topologia, zero-copy, cancellazione, file, buffer in prestito, reclamation di pagine e orologio. |

## Uso e interfacce

```rust
//! Guida il backend deterministico di caos su un singolo thread: sonda la topologia simulata, invia con zero-copy in due fasi,
//! annulla il future mentre il kernel detiene ancora il buffer, trasmette in streaming il file simulato nella socket simulata,
//! prende in prestito buffer di ricezione gestiti e restringe le pagine di slot da 4KB.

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

/// Seme del flusso di guasti riproducibile.
const SEED: u64 = 0x5eed_cafe;
/// Carico per la dimostrazione zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Carico da scrivere nel file simulato.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Carico immesso nella ricezione gestita.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Numero di nanosecondi in un millisecondo simulato.
const NS_PER_MS: u64 = 1_000_000;
/// Numero di slot inviati nella dimostrazione di riduzione delle pagine, superiore a due pagine da 4KB.
const BURST_CNT: usize = 130;

/// Esegue il polling di `fut` tra i passi del ciclo fino al completamento.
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

/// Stampa la topologia con 12 CPU e due nodi e un posizionamento dei core.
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

/// Esegue un invio zero-copy in due fasi e restituisce lo stesso buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Prima fase: il kernel consegna `MORE` e trattiene il buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Seconda fase: `NOTIF` risveglia il future e restituisce lo stesso buffer.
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

/// Scarta il future zero-copy mentre il kernel detiene ancora il buffer.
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

  // Il future è scomparso, ma lo slot detiene ancora il buffer.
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

/// Scrive nel file simulato, riserva spazio e lo trasmette in streaming nella socket simulata.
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

/// Prende in prestito buffer di ricezione gestiti e tollera l'esaurimento iniettato.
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

/// Riempie alcune pagine di slot, quindi restituisce le pagine libere all'allocatore.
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
  // Attende che il completamento tardivo della pagina reclamata arrivi e venga scartato.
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

/// Legge due orologi e avanza manualmente il tempo del driver.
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

/// Stampa i contatori raccolti dal motore di caos.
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

Per una demo completa ed eseguibile, vedere [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfacce

### Driver e piattaforma

`MockPlatform` implementa `Platform`: `probe_topo` restituisce `MockTopo`, `new_driver` restituisce il driver e il handle di wake; i tipi associati `Topo`, `Wake` e `Driver` sono rispettivamente `MockTopo`, `MockWake` e `MockDriver`.

`MockDriver` detiene lo stato dell'intero loop di test e può essere utilizzato solo sulla thread che lo ha creato.

- `new` / `with_chaos`：crea un driver tranquillo secondo `DriverCfg`, oppure con una configurazione esplicita del caos; entrambi restituiscono `Rc<Self>` e `MockWake`. Un `DriverCfg` con geometria non valida viene rifiutato con `InvalidInput` prima di registrare lo stato di qualsiasi driver.
- `tick`: sposta la coda di stasione nella lista in-flight e avanza di un passo, restituendo il numero di operazioni completate in questo passo.
- `advance_clock` / `now_ns`: avanza manualmente o legge il tempo simulato.
- `chaos_stat`: restituisce un'istantanea dei contatori.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: numero di slot in-flight, numero di pagine da 4 KB, valore iniziale della generazione e pagine reclamate cumulativamente.
- `raw_wait_slot_cnt`：numero di slot di attesa per la prontezza originale; se è zero, non vi sono slot persi.
- `tcp_pair` / `uds_pair`: crea una coppia di endpoint di stream già connessi.
- `set_direct_io`: sceglie se accettare aperture senza buffering.
- `take_wake_cnt` / `take_wake_record`: legge e azzera il record di wake locale; quest'ultimo restituisce anche il nucleo di origine dell'ultima registrazione in thread proprietario tramite `wake_from_core`.
- Implementa `Clock`: `now_ns` inoltra all'orologio simulato.
- Implementa `IoDriver`: `flush_submit` sposta la coda temporanea, `submit_wait` avanza di un solo passo virtuale e ignora `timeout`, `reclaim_idle` reclama immediatamente le pagine inattive, `local_wake` restituisce un handle di risveglio che punta a questo loop. Il mock non mette in park thread reali: lo stato della rete e dei file appartiene al thread proprietario e tra i due passi non esiste alcuna sorgente esterna in grado di completare operazioni; un risveglio remoto si limita a `unpark` del thread proprietario, che per essere osservato richiede un park reale. Un blocco reale romperebbe inoltre il determinismo e impedirebbe a Miri di eseguire i controlli, quindi la semantica di attesa richiede che il chiamante esegua il polling del completamento e avanzi di nuovo; non va interpretata come la semantica bloccante di `submit_wait` del kernel.
- Implementa inoltre `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` e `FsDriver`, accodando richieste di file e socket nella medesima lista in-flight.

### Configurazione di caos e contatori

`ChaosCfg` descrive i tassi di guasto; i campi percentuali vengono troncatti a 100 quando impostati tramite i metodi `with_*`.

- `seed`: seed del flusso casuale riproducibile.
- `reorder_pct`: percentuale di completamenti fuori sequenza.
- `short_io_pct`: percentuale di trasferimenti abbreviati.
- `short_max_len`: massimo numero di byte per i trasferimenti abbreviati.
- `enobufs_pct`: percentuale di fallimenti nell'allocazione del buffer gestito.
- `zc_notif_delay_max`: numero massimo di tick di ritardo prima della notifica zero-copy, garantito diverso da zero a livello di tipo.
- `stale_cqe_pct`: percentuale di completamenti tardivi lasciati pendenti.
- `reclaim_every_tick`: frequenza in tick per la reclamation delle pagine inattive; zero indica disattivazione.
- `new`: configurazione quieto, nessuna iniezione di guasti; `Default` è equivalente a `new(0)`.
- `stress`: configurazione ad alta intensità, fuori sequenza 40%, trasferimenti abbreviati 35%, limite trasferimenti abbreviati 64 byte, esaurimento 15%, ritardo notifica 3 tick, tardivi 30%, reclamation ogni 16 tick.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sovrascrive singolamente i campi corrispondenti.

`ChaosStat` conserva i contatori: `submit_cnt` invii, `complete_cnt` completamenti, `reorder_cnt` riordini, `short_io_cnt` trasferimenti brevi, `enobufs_cnt` esaurimenti (contati sia l'esaurimento della pool sia quello iniettato), `zc_more_cnt` completamenti iniziali con `MORE`, `zc_notif_cnt` completamenti notificati, `cancel_cnt` task in corso scartati, `orphan_drop_cnt` slot orfani rilasciati (contati sia gli slot orfani rilasciati al completamento sia gli endpoint non adottati rilasciati alla distruzione di qualsiasi thread), `stale_cqe_injected_cnt` completamenti tardivi iniettati, `stale_cqe_ignored_cnt` completamenti tardivi scartati, `reclaim_page_cnt` pagine recuperate.

`is_enobufs` stabilisce se un errore è un esaurimento iniettato: è classificato come `OutOfMemory` e il codice di sistema è uguale al marcatore di iniezione `105`. Il valore d'errore non richiede allocazioni; l'esaurimento del pool e quello iniettato restituiscono lo stesso errore.

### Topologia

`MockTopo` simula 2 nodi a accesso non coerente alla memoria, ciascuno con 2 core di performance e 2 core di efficienza energetica; ogni core di performance ha 2 fratelli in hyperthreading, per un totale di 12 processori logici.

- `new` / `with_cpu_li` / `Default`: costruisce il layout predefinito oppure in base alla lista di processori fornita dal chiamante.
- `reset_pin`: cancella il record di binding del core della thread corrente.
- `Topology`: `probe` restituisce il layout fisso, `allowed_cpu_li` fornisce la lista di processori, `pin_current` registra il processore attuale, `pin_verify` verifica il record.

### Wake

`MockWake` è un handle di wake cross-thread, implementa `RemoteWake`.

- `wake` / `wake_from_core`: sulla thread proprietaria accumulano il conteggio; `wake_from_core` registra anche il nucleo di origine; su altre thread entrambi chiamano solo `Thread::unpark` senza modificare il registro.
- Le wake in arrivo dopo la distruzione del driver non ricreano le voci del registro; il registro thread-local non persiste.
- `MockDriver::take_wake_record` legge e azzera il conteggio e l'ultimo nucleo di origine; `take_wake_cnt` restituisce solo il conteggio, azzera anch'esso il record.

### Orologio

`MockClock` è un orologio monotono che non legge l'ora del sistema operativo.

- `new`: si ferma all'istante zero.
- `now_ns` / `tick_cnt`: nanosecondi correnti e numero di passi eseguiti.
- `advance` / `advance_ns`: avanza per intervallo di tempo o per numero di nanosecondi, con somma saturata.
- `step_tick`: avanza del numero di nanosecondi indicato e incrementa il conteggio dei passi di uno.
- `Clock::now_ns`: omonimo del metodo intrinseco, inoltra alla medesima lettura.

### File system

`MockFs` è l'implementazione in memoria pura dietro `FsDriver`: la directory root è `/`, i percorsi vengono suddivisi per `/` e `\` con risoluzione di `.` e `..`, ogni file aperto corrisponde a un handle, l'elenco directory è ordinato per nome. `MockFile` è un handle numerato che implementa `Debug`.

- All'apertura vengono controllati `direct`, `create`, `create_new` e `truncate`; il percorso padre deve essere una directory; la creazione esclusiva restituisce `AlreadyExists` se il nome è già occupato (inclusi i symlink pendenti), senza seguire il symlink dell'ultimo segmento.
- Un'apertura in sola appendice conferisce i permessi di scrittura; le scritture vengono sempre aggiunte in coda al file; un file nuovo utilizza i bit di permesso forniti dal chiamante, senza applicare l'umask del sistema ospite; la riapertura non modifica i permessi esistenti.
- La lettura e la scrittura vengono verificate in base alla modalità di apertura; le scritture in appendice vengono aggiunte in coda al file; una scrittura non vuote estende il file con zero; una scrittura vuota restituisce zero, senza modificare la lunghezza né il timestamp; `file_alloc` si limita a prenotare spazio; `file_set_len` modifica la lunghezza; le lunghezze che superano lo spazio indirizzabile vengono rifiutate, e un fallimento della prenotazione restituisce memoria insufficiente.
- Un handle originale registrato mantiene la modalità di apertura e l'inode al momento della registrazione; può essere assunto una sola volta e la chiusura successiva all'assunzione rilascia la referenza originale.
- Le operazioni su directory coprono creazione, creazione ricorsiva, eliminazione di file, eliminazione di directory vuote, rinomina, sincronizzazione di directory e elenco; la directory root non può essere eliminata o rinominata, e la rinomina non può spostare una directory nel proprio sottodominio.
- Percorsi non UTF-8 validi, intervalli che superano lo spazio di indirizzi, directory non vuote, ecc., vengono mappati sul corrispondente `io::ErrorKind`.

Il tipo associato `File` di `FsDriver` è `MockFile`; i metodi includono `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` di `SendFileDriver` legge l'intervallo specificato dal file simulato e lo scrive sull'endpoint di stream, restituendo il numero effettivo di byte.

### Pool di buffer e socket

`MockBufPool` viene creato da `NetDriver::buf_pool_new` e conserva un numero fisso di blocchi inizializzati a zero.

- `total_cap` / `buf_len` / `free_cnt`: numero totale di blocchi, byte per blocco e numero attuale di blocchi liberi.
- Un fallimento nell'acquisizione di un blocco restituisce `ENOBUFS`, e anche un esaurimento iniettato arriva allo stesso errore; `buf_acquire` condivide lo stesso contatore di iniezione con i vari percorsi di ricezione gestiti, pertanto l'esaurimento del pool nella ricezione gestita dei pacchetti UDP è visibile anche nel mock.
- `MockManagedBuf` è un blocco in prestito: `as_slice` restituisce il prefisso inizializzato, `cap` restituisce la capacità totale del blocco; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` e `SetLen`; alla distruzione restituisce il blocco al pool.

`MockSock` è un handle di socket registrato sul driver. `MockUnboundSock` è un handle aperto dal driver ma non ancora consegnato all'event loop; `sock_adopt` verifica il driver e il thread proprietario, e un handle estraneo restituisce `Unsupported`; un handle accettato ma non adottato, indipendentemente dal fatto che venga distrutto su questo thread o su un altro, scrive l'identificativo dell'endpoint nella coda di rilascio condivisa del driver, che lo rilascerà al passo successivo, in conformità con il contratto `Send` e di proprietà lineare di `UnboundSock`.

I metodi di `NetDriver` sono `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`; i due metodi di presa in carico da socket della stdlib restituiscono `Unsupported`.

`TcpDriver` sovrascrive `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`; `tcp_connect_with` stabilisce la connessione prima di inviare il buffer. Le connessioni accettate da un ascolto con jolly utilizzano come indirizzo locale il target della dial del client; quando le porte temporanee si esauriscono, il bind restituisce `AddrInUse`. Un accept su un socket di flusso su cui non è stato chiamato `listen` si completa con `InvalidInput`.

`UdpDriver` copre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` e `udp_send_gso`, oltre a `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` e `try_send_gso` non bloccanti. `udp_recv_meta_from` e i percorsi batch riportano gli stessi metadati: `len` non supera la capacità del buffer di ricezione, `truncated` segnala che il datagramma è stato troncato, la dimensione del segmento e i bit ECN sono conservati invariati; il `udp_recv_managed_from` predefinito acquisisce blocchi tramite `buf_acquire`, condividendo l'iniezione di esaurimento con le altre acquisizioni gestite. Il payload di segmento predefinito è di 1472 byte, le porte effimere dei datagrammi sono allocate a partire da 50000 e, in caso di esaurimento, il bind restituisce `AddrInUse`.

`UdsDriver` copre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; la tabella di ascolto per percorso garantisce che un dato percorso possa essere legato solo una volta; l'indirizzo locale è rappresentato dall'indirizzo non specificato.

### Estensione della simulazione di caos

- `ExtChaosCfg` e `ExtChaosStat`: iniezione rispettivamente di overflow del monitoraggio delle directory (`watch_overflow_pct`), disordine (`watch_reorder_pct`), conflitti di byte lock (`lock_conflict_pct`), quota massima di handle UDS (`handle_quota_cap`) e troncamento dei messaggi di controllo (`cmsg_trunc_pct`).
- Copertura del contratto: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, lock a range, timestamp e I/O vettoriale), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` e `TtyDriver`, tutti mantenuti su singolo core senza chiamate di sistema e adattati alle verifiche rigorose di Miri.
- Handle corrispondenti: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` restituisce il `MockSpawnRecord` per quel pid, registrando programma, argomenti, ambiente, directory di lavoro, handle ereditati, segnali consegnati e stato pendente.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
