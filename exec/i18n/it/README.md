# hio_exec

Kernel di scheduling a core singolo di hio. Un thread del sistema operativo occupa in esclusiva un core di esecuzione; task, code di ready, wheel temporali e pool di blocco appartengono tutti a tale thread. Il percorso caldo di scheduling non utilizza lock né emette istruzioni atomiche.

Offre tre funzionalità al livello superiore: creare e risvegliare task, risvegliare task in base a una scadenza e affidare le chiamate bloccanti a thread esterni al core. Gli eventi di completamento vengono inseriti dal driver del chiamante, quindi lo stesso kernel può funzionare sia su driver di piattaforme reali sia su un backend di test deterministico puramente in memoria.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Conteggio dei riferimenti con bias: nell’intestazione del task da 56 byte il thread proprietario usa conteggi ordinari; solo i waker clonati tra core usano il conteggio remoto, mentre risveglio, clonazione e rilascio locali sono semplici letture e scritture.
- Slot per task a paginazione: cinque classi di dimensione da 128 a 2048 byte, allineate su 16 byte, tagliate da pagine di 16 KiB. Ogni core mette in cache i blocchi liberi; il percorso caldo di spawn e completamento non emette istruzioni atomiche e l'indirizzo resta invariato per l'intera durata del task. Quando tutti i blocchi di una pagina vengono restituiti, la pagina viene riconsegnata direttamente all'allocator globale; una classe di dimensione non utilizzata per un intero tick a 1 Hz fa flush dei blocchi in cache alla pagina, così un core inattivo non trattiene memoria per lunghi periodi. Un future con requisiti di allineamento superiori a 16 byte ricade su un'allocazione di heap indipendente.
- Wakeup radice a zero atomiche: il wake-up del future radice di `block_on` colloca il contatore di riferimenti e la flag di wake-up nelle unità ordinarie del thread proprietario; wake-up locali, clonazione e rilascio non emettono istruzioni atomiche. Solo i wake-up clonati su un altro thread vengono promossi a riferimenti forti e notificano il loop tramite campi atomici. Il wake-up inter-core viene emesso tramite uno slot di hook senza lock, eliminando la necessità di lockare a ogni wake-up; al segnale di chiusura si attende prima che i segnali inter-core in volo terminino, poi si convertono i riferimenti locali residui in contatori di riferimenti forti e il wake-up tardivo viene recuperato dall'ultimo thread che lo rilascia.
- Loop a singola entry: l'esecutore effettua un'unica entry nel contesto per ogni giro; ticket di wake-up, avanzamento del tempo e drive dei task riutilizzano lo stesso stato di entry. Un giro senza timer campiona in modo pigro il clock di recovery ogni 64 giri; i loop inattivi o puramente locali non chiamano più il clock a ogni giro.
- Spin adattivo guidato da wake-up remoti: il budget di stallo viene resettato a `SHORT_SPIN_CNT` solo quando un ticket effettivamente torna inter-core o quando il future radice osserva un wake-up remoto; a ogni spin senza lavoro il budget si dimezza. Un loop I/O a core singolo ha così zero spin prima di attendere in kernel, ma riesce a catturare il wake-up immediatamente successivo a un burst da un producer remoto.
- I task non mantengono riferimenti: i task derivati tramite un contesto di core registrano solo il numero del contesto, il puntatore alla casella in ingresso e la generazione; spawn e rilascio evitano ciascuno un'operazione di conteggio riferimenti. I ticket inter-core cadono direttamente nella casella in ingresso, senza più scansioni della tabella di registrazione globale. La casella viene riutilizzata per generazione; i ticket scaduti restano al mittente, così un wake-up tardivo non scrive nel nuovo contesto.
- Coda dei task pronti senza allocazioni: un anello fisso da 2 KB resta residente nella cache L1; vi sono inoltre uno slot per il risveglio più recente e una lista intrusiva di overflow che riutilizza i campi dell’intestazione del task. Quando il picco si esaurisce, la coda torna a occupare uno spazio fisso.
- Temporizzazione a tempo costante: una ruota temporale a bitmap con 64 slot su 4 livelli occupa in totale 4 KB; la scadenza successiva viene determinata in un'unica passata tramite rotazione della bitmap e conteggio degli zeri di coda, saltando tutti gli slot vuoti; è inoltre disponibile un `TimerSlot` indipendente, ricaricabile in loco e annullabile. `with_tick_ns` consente di impostare il tick a 250 µs o 500 µs; la disposizione a 64 slot su 4 livelli e l'occupazione di 4 KB restano invariate, mentre la durata massima rappresentabile in un ciclo completo si riduce al diminuire del tick; le scadenze sub-tick seguono un percorso rapido a nanosecondi precisi: finché non è giunto il termine la lista collegata non viene modificata; in caso di cascata tra livelli l'intera lista delle scadenze viene ridistribuita in blocco, mantenendo l'ordine FIFO all'interno dello stesso slot. L'annullamento in blocco esegue un solo ricalcolo dopo la rimozione del valore minimo corrente, evitando un nuovo scan elementare.
- Orologio a muro pigro e hook post-sveglia: `now_ns` / `now_ms` leggono l'orologio monotono memorizzato nella cache per turno dell'esecutore; `wall_clock_us` / `wall_clock_ms` impiegano una calibrazione pigra per evitare chiamate di sistema `clock_gettime` ad alta frequenza; `register_wake_hook` consente a pool di connessioni o macchine a stati di registrare callback a basso costo da eseguire al ritorno dal kernel dopo una sveglia, su base generazionale.
- Scheduling a gruppi ponderati: i gruppi di scheduling ausiliari vengono selezionati in base al tempo di esecuzione virtuale scalato minimo; la conversione delle quote impiega il reciproco fisso precalcolato, sufficiente una moltiplicazione-accumulo e uno shift a destra per la contabilizzazione, senza più divisioni intere; ogni poll addebita in base alla differenza dell'orologio a muro, con una singola addebitazione limitata superiormente da una slice collaborativa; il tempo in cui un thread del core viene preemptato dal sistema operativo non viene imputato al gruppo preemptato; anche un blocco effettivo all'interno del poll viene addebitato come una sola slice, poiché il thread occupa già l'intero core e il task bloccato dovrebbe essere delegato al pool di blocchi; i core che non hanno mai utilizzato gruppi ausiliari saltano completamente il reset di inattività.
- Recupero della memoria inattiva: un hook di recovery a 1 Hz avanza con il loop; tabelle di slot, pool di buffer o driver possono così restituire la memoria fisica inattiva, senza bisogno di un task periodico dedicato. Gli hook risiedono in una tabella di slot densa con generazione; deregistrazione e verifica di attività sono a tempo costante, la snapshot del tick riusa lo stesso buffer e in regime stazionario non avvengono più allocazioni. Le classi di dimensioni inattive della tabella di slot dei task sono agganciate a questo stesso tick, e il tempo del prossimo recovery viene incluso nel limite di stallo solo se esistono effettivamente blocchi in cache.
- Pool di blocco a avvio pigro: il primo task bloccante crea il thread worker; dopo il timeout di inattività il thread si auto-termina, e i core che non usano la capacità di blocco non lasciano thread residui. Il risultato viene restituito tramite un canale a singolo valore senza lock; il thread attendente non locka durante il polling, e sia la cancellazione che la chiusura del pool si traducono in errori espliciti.
- Chiusura ordinata: l’esecutore chiude per prima cosa il risveglio radice, poi annulla i task attivi, svuota la ruota temporale, esegue il join dei thread di lavoro e solo alla fine rilascia il driver; i risvegli tardivi raggiungono soltanto un segnale già chiuso.
- Doppia traccia `no_std` + `alloc`: la feature predefinita `std` fornisce orologio di sistema, pool di thread bloccanti e conversione errori della libreria standard; disattivando le feature predefinite, il kernel di scheduling, la wheel temporale e le caselle in ingresso dei ticket si compilano integralmente; lo stato locale passa a essere gestito da un'interfaccia di slot unificata. Le piattaforme bare-metal possono registrare con `register_bare_tls_hook` un callback "numero di core corrente + puntatore allo slot per core"; in assenza di registrazione si ricade sullo slot statico incorporato del core 0.

## Struttura dei file

- `src/lib.rs`: panoramica a livello di pacchetto ed esportazione delle interfacce pubbliche.
- `src/task/`: intestazioni dei task, conteggio dei riferimenti con bias, macchine a stati e handle grezzi dei task.
- `src/slab.rs`: cache per slot di task per classe dimensionale e per core, suddivisione in blocchi da 16 KiB e riciclo a livello di pagina.
- `src/tls.rs`: slot unificati per lo stato per-core, dati thread-loc dell'host e callback per slot in modalità bare-metal.
- `src/cold_mutex.rs`: mutua esclusione per percorsi freddi: `Mutex` dell'host o spinlock a un byte in modalità bare-metal.
- `src/portable.rs`: convergenza in caso di panic, terminazione per overflow del conteggio dei riferimenti e resa del tempo di esecuzione come fallback.
- `src/waker.rs`: tabelle di risveglio a doppio percorso, waker presi in prestito e caselle di posta per ticket inter-core.
- `src/queue/`: anello delle task pronte, liste di overflow, budget collaborativo e contesto per-core.
- `src/sched/`: preemptione cooperativa a slice temporale e code eque a pesi (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: time wheel, primitive di sleep e timeout, timer periodici, `TimerSlot` ricaricabile in-place, hook di riutilizzo a 1 Hz (`ReclaimSlot`) e hook post-riprosso.
- `src/blocking.rs`: pool di thread per blocchi creati on-demand e terminati in inattività (solo `std`).
- `src/blocking_job.rs`: unità di type erasure per task bloccanti, slot a valore singolo per il risultato e `BlockingHandle` (solo `std`).
- `src/stack.rs`: calcolo del basso stack dei thread worker (`worker_stack_byte`, solo `std`).
- `src/exec/`: ciclo dell'esecutore, orologio di sistema e sequenza di spegnimento.
- `src/step.rs`: ponte di avvio a singolo passo non bloccante per l'event loop host (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` con gate a bordo per lo sleep a tre stati del core e maniglia di risveglio diretto a zero atomici `TaskWakeRef`.
- `src/ui_wake.rs`: ponte di risveglio UI host `UiWakeBridge` con fusione dei bordi cross-thread.
- `src/join.rs`: handle per l'unione di task ed estensioni dei risultati.
- `src/comb.rs`: `join`, `try_join`, `select` ed `Either` senza allocazioni.
- `src/error.rs`: cause di fallimento dei task.
- `examples/exec_loop.rs`: esempio completo: spawn di task derivati, cessione del tempo, temporizzazione, blocchi e pulizia allo spegnimento.

## Utilizzo e interfacce

```rust
//! Guida un `Executor` su un backend mock deterministico: spawn di task,
//! yield cooperativo, attesa di sleep, interval e timeout, offload di un
//! closure bloccante, montaggio di un hook di recovery a 1 Hz, e dimostrazione
//! della cancellazione dei task di sfondo alla distruzione dell'esecutore.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Conta i tick di recovery ricevuti.
struct TickHook {
  /// Numero di tick ricevuti.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Imposta una flag quando il future che lo detiene viene scartato.
struct DropProbe {
  /// Flag condiviso con il thread principale.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valore di esempio raccolto.
struct Summary {
  /// Output del task derivato, letto tramite `JoinResultExt`.
  joined: u32,
  /// Output di un task derivato tramite l'ingresso libero.
  nested: u32,
  /// Output della closure bloccante offloadata.
  offloaded: u32,
  /// Numero di tick di recovery ricevuti durante il sonno del future radice.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Il task derivato effettua tre yield prima di produrre il valore.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'ingresso libero punta al contesto di entry di questo thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // La closure bloccante viene eseguita fuori dal core e riporta il risultato tramite il loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un tick per periodo, forniti dalla stessa wheel di 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Il sleep interno supera il deadline, quindi la corsa scade per prima.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Il task cancellato riporta la cancellazione anziché un valore di ritorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Dopo che l'orologio simulato ha superato un intervallo, l'hook a 1 Hz viene attivato.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Il task di sfondo è in stallo qui; lo scarto dell'esecutore lo cancella.
    // La sonda è catturata dal future, quindi un task non pollato la scarta comunque.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Per una demo completa, vedere `examples/exec_loop.rs`, eseguita sul backend di test deterministico.

## Interfaccia

### Esecutore

`Executor<D, C = SystemClock>` in `std` è legato di default all'orologio di sistema, combinando un contesto core con un driver; in bare metal `not(feature = "std")` non c'è l'orologio di sistema, quindi `Executor<D, C>` deve specificare esplicitamente il tipo di orologio. Un'unica implementazione generica supporta entrambe le build; il ciclo e l'ordine di shutdown vengono scritti una sola volta.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: costruzione rispettivamente con l'orologio di sistema (di default o con tick periodico specificato), l'orologio del driver stesso o un orologio arbitrario; `new` e `with_tick_ns` sono disponibili solo in `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: recupero del driver, del contesto core, della maniglia di risveglio del loop, ingresso nel contesto, oppure ottenimento del gate a bordo per lo sleep `CoreState` del core.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: generazione di task nel gruppo di default o in un `SchedGroup` specificato, e impostazione o lettura della quota del gruppo di scheduling.
- `spawn_blocking`, `set_blocking_cfg`: invio di closure bloccanti e impostazione della loro configurazione prima della creazione del pool; entrambi presenti solo in `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: installazione o lettura del budget di polling; `PollBudget` è suddiviso in budget per task cooperativi e budget di busy polling in user space; `from_mode` mappa `PollMode::BusyPoll` in una finestra di spin non superiore a `MAX_BUSY_POLL_US` (50 µs), mentre le altre strategie di attesa mantengono il budget di interruzione; `set_backoff_from_profile` scrive i livelli di spin e yield del profilo hardware nella configurazione di backoff globale.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: aggiunta o rimozione dell'hook di riutilizzo a 1 Hz o della callback di risveglio attivata dopo il ritorno da un'attesa bloccante.
- `set_ui_wake`, `clear_ui_wake`: installazione o rimozione di `UiWakeBridge`, fusione dei risvegli remoti per attivare l'event loop UI host, e ricarica automatica del latch a bordo all'inizio di ogni `poll_step`.
- `block_on`: guida il future radice. A ogni giro si svuotano prima i ticket inter-core, si avanza la wheel temporale e i tick di recovery e si esegue un giro di budget cooperativo; il percorso rapido a core singolo passa direttamente al giro successivo se la coda locale, i ticket pendenti o il wake-up radice contengono ancora lavoro, e attende solo quando tutti e tre sono vuoti. In assenza di timer e con `has_dirty_reclaim()` del driver false si passa `None` per un blocco infinito; altrimenti si attende in modo limitato al deadline più prossimo. Il controllo della coda locale vuota legge solo il contatore di lunghezza, senza scansionare l'anello di ready. Un giro in cui la wheel non ha deadline, non ha hook di recovery e il driver non è dirty salta la lettura del clock; la lettura resta ferma all'ultima posizione di avanzamento. I deadline relativi e i tick periodici montati successivamente aggiornano prima la lettura con il clock, poi la risolvono in tempo assoluto. Il reingresso all'interno di un future guidato dallo stesso esecutore restituisce un errore diretto.
- `poll_step`: avanza una iterazione del budget locale in modo non bloccante; il harvesting I/O usa rigorosamente `Duration::ZERO` senza bloccare il thread chiamante; restituisce `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` per l'event loop UI host che pianifica la prossima schedulazione.
- Implementa `Clock` e `LocalSpawn`; il distruttore chiude il segnale, annulla i task, esegue il join dei thread di lavoro e rilascia il driver secondo un ordine fisso.

`SystemClock` ha come origine `Instant` e restituisce letture in nanosecondi monotoni, escludendo il tempo di hibernation del sistema; è disponibile solo in regime `std`. Sul bare-metal il chiamante fornisce il proprio `Clock` tramite `with_clock`.

### Contesto del core e task

`CoreContext` contiene la coda dei task pronti, la tabella dei task attivi, la ruota temporale, l’inbox dei ticket tra core e il pool di blocco.

- `new`, `with_now_ns`: creano un’istanza partendo da zero o da una lettura specificata.
- `enter`: ingresso nel contesto fino alla distruzione di `CoreGuard`; `spawn` e `spawn_in` generano task nel gruppo di default o in un gruppo specificato; `set_group_share` e `group_share` leggono e scrivono la quota del gruppo.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eseguono un ciclo nell’ambito del budget cooperativo, proseguono fino all’inattività oppure elaborano solo i ticket remoti.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanzamento e interrogazione della timeline; `next_deadline_ns` legge la cache aggiornata ad ogni montaggio, smontaggio e avanzamento; la query stessa non fa borrow del time wheel.
- `next_slab_reclaim_ns`: il prossimo tick a 1 Hz per il riutilizzo degli slot di task inattivi; restituito solo se esistono blocchi in cache; se la lettura ha già raggiunto `u64::MAX` e un ulteriore tick causerebbe overflow, restituisce `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` sono presenti solo in `std`.

La coda delle task pronte è guidata da `CoreContext::drive_budget` e `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` e `clear` sono dettagli di layout interni al crate. `drive_budget` restituisce `DriveStat { polled, has_more }`. `COOP_BUDGET` è il budget collaborativo pubblico; capacità dell'anello, limite di prelievi consecutivi LIFO e forma fissa sono costanti di layout interne al crate, non nominate dall'esterno.

- Ingressi liberi: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share` e `try_group_share` consentono di distribuire attività e di interrogare o regolare il peso del gruppo nel contesto attualmente attivo.
- Condivisione e preemption collaborative: `yield_now` restituisce `YieldNow`, cedendo il controllo una volta e delegando la riorganizzazione al lato FIFO; `maybe_yield` restituisce `MaybeYield` e cede il controllo solo quando lo slice temporale è esaurito; `need_preempt`, `preempt_slice_ns` e `set_preempt_slice_ns` leggono e configurano lo slice temporale collaborativo per core (valore predefinito `DEFAULT_PREEMPT_SLICE_NS`).
- Gruppi di scheduling ponderati: `SchedGroup` (che include `DEFAULT`, `from_raw`, `as_u8` e `index`) identifica il numero del gruppo, con limite superiore `MAX_SCHED_GROUP` e peso predefinito `DEFAULT_SHARE`.
- Combinatori senza allocazione: `join`, `try_join`, `select` ed `Either` eseguono polling concorrente o corsa a numero di operandi fisso sulla pila del chiamante.
- Handle delle task: `RawTask` fornisce scheduling, annullamento, risveglio e collegamento a livello di task; `TaskSched` è il contratto di scheduler associato alla task, `TaskHdr` è un'intestazione di task fissa a 56 byte e `current_owner_id` restituisce l'ID del proprietario del thread corrente.

Il task di join che attende `JoinHandle<T>` viene inserito dall'avviso di completamento nell'estremità FIFO anziché nello slot di wake-up più recente: i task sibling che hanno appena completato finiscono tipicamente nello stesso giro, e far correre prima il joiner lo farebbe semplicemente bloccare di nuovo. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; in regime `std` l'alias equivale a `io::Result<T>`, in bare-metal a `hio_trait::IoResult<T>` indipendente dall'allocazione; fornisce `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` offre sul risultato `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permettendo di distinguere cancellazione da panico.

### Temporizzazione

`TimerWheel` è una ruota temporale a bitmap su 4 livelli; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` coprono montaggio, revoca, avanzamento e interrogazione; `SLOT_CNT` e `WHEEL_SPAN` sono costanti di layout interne al crate, `NS_PER_TICK` è il tick predefinito pubblico, `NS_PER_TICK_NZ` è la sua forma `NonZeroU64` destinata ai costruttori di tick; `tick_ns` e `span_ns` riportano rispettivamente il tick corrente e la durata massima rappresentabile. `WHEEL_SPAN` è sempre espresso in tick (2²⁴ tick), pertanto `span_ns = WHEEL_SPAN × tick_ns`: con il valore predefinito di 1 ms corrisponde a circa 4,7 ore, con 250 µs a circa 70 minuti, con 125 µs a circa 35 minuti.

`sleep` e `sleep_until` restituiscono `Sleep` incorporante un `TimerNode`, senza allocare memoria; il nodo viene inizializzato in loco al primo polling, pertanto il future interno è già pronto. `Timeout`, che non effettua mai polling, scrive solo la descrizione della scadenza senza costruire il nodo; `node` restituisce `None` prima del suo primo polling. `timeout` e `timeout_at` restituiscono `Timeout<F>` e segnalano il timeout con `Elapsed`; `interval` restituisce `Interval` e `tick` avanza a intervalli regolari saltando i tick arretrati. `Deadline` accetta un `Instant` (solo con `std`) o una lettura in nanosecondi. `TimerSlot` è uno slot timer riutilizzabile su cui si possono ripetere in loco `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` e `poll_elapsed`; ricaricarlo alla stessa scadenza è un'operazione nulla.

`now_ns`, `now_ms`, `try_now_ns` e `try_now_ms` leggono l'orologio monotono del contesto corrente; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` e `try_set_wall_clock_us` (solo con `std`) leggono e scrivono l'orologio Unix a calibrazione pigra.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` gestiscono gli hook di reclamation a 1 Hz per il contesto entrante, con periodo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` riporta il numero di nodi attivati e il numero di hook eseguiti in un singolo avanzamento. `ReclaimId` registra il contesto proprietario e la chiave dello slot con generazione, ed è `!Send`; `ReclaimSlot` gestisce la registrazione idempotente e la deregistrazione alla distruzione tramite RAII all'interno della struttura host. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` e `WakeHookId` gestiscono callback a basso sovraccarico eseguite immediatamente al ritorno da un blocco del kernel.

`WeakReclaim<T>` degrada `Rc<T>` a riferimento debole e poi lo registra; il ritmo di reclamation non prolunga la vita del proprietario: ogni tick tenta una sola promozione, se il proprietario è già stato rilasciato diventa un no-op, `is_alive` e `has_reclaim` restituiscono entrambi `false`, e il loop idle si arresta indefinitamente in base a ciò. `new` incapsula il proprietario, `is_alive` verifica direttamente la vitalità.

Una volta che l'orologio avanza fino a `u64::MAX`, non esiste un tick successivo: la query del termine di reclamation restituisce `None`, le attivazioni vengono trattate come prive di termine, il ciclo non va in overflow a zero e gli hook non vengono eseguiti ripetutamente a ogni iterazione.

### Pool di blocco

L'intero pool di blocco risiede sotto la feature `std`. `BlockingPool` crea il primo thread worker solo al primo `spawn`; i thread inattivi oltre `idle_timeout` si auto-terminano.

- `new(cfg)`, `with_wake(cfg, wake)`: crea la pool secondo la configurazione; quest'ultima include una fonte di risveglio del loop.
- `spawn`: invia una closure e restituisce `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: osservano i conteggi o chiudono il pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: limite predefinito `DEFAULT_MAX_THREAD`, tempo di inattività predefinito `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` è un hook eseguito una sola volta da ogni thread di lavoro prima della prima attività, senza operazioni di default; la piattaforma può utilizzarlo per configurare l'associazione ai core efficienti o la QoS in background.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` e offre `is_finished`, `cancel` e `abort`; quando l’handle viene eliminato, il task viene annullato.
- `spawn_blocking`, `try_spawn_blocking` e `worker_stack_byte`: inviano una closure al contesto attualmente entrante, oppure calcolano il limite inferiore dello stack dei thread di lavoro (almeno 8 MiB, in risposta a `RUST_MIN_STACK`).

### Risveglio tra core ed errori

- `WakeDrainQueue` e `WakeReturn`: `WakeDrainQueue` è la casella di ricezione dei ticket lato thread proprietario, mentre `set_remote_wake` installa una sorgente di risveglio ciclica; `WakeReturn` è il gestore del produttore consegnato al thread remoto. I ticket inter-core vengono depositati direttamente nel puntatore della casella di ricezione della registrazione della task, senza passare attraverso alcun registro né acquisire lock; le caselle di ricezione vengono riutilizzate per generazione, e i ticket con generazione non corrispondente vengono restituiti al mittente; al momento della distruzione del contesto, tornano al pool di riutilizzo in-processo.
- `CoreState` e `TaskWakeRef`: `CoreState` incapsula il gate di controllo dei fronti di sonno tra thread ed esporta le quattro costanti di stato `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` e `CORE_PENDING`; `TaskWakeRef` è un gestore di risveglio diretto a 8 byte, con atomiche a zero, costruito, risvegliato e rilasciato senza atomiche sul thread proprietario.
- `UiWakeBridge`: unisce i segnali di risveglio tra thread attorno all'`UiWakeAdapter` della piattaforma, fornendo `new`, `adapter`, `is_armed` e `rearm_latch`.
- `BareCoreTlsSlot` e `register_bare_tls_hook`: forniti solo con `not(feature = "std")`, per pubblicare slot statici per core e callback su piattaforme bare-metal.
- `ExecError`: distingue tra cancellazione del task, panico del task, assenza di un esecutore ed esecutore già chiuso; in ambiente `std` viene convertita in `std::io::Error`, mentre in ambiente bare metal viene convertita in `hio_trait::IoError`, codificando inoltre la causa specifica nel campo del codice di sistema originale, così che `JoinResultExt` possa ancora distinguere tra cancellazione e panico. `TaskWakeRef` mantiene un handle atomico a 8 byte, mentre `TaskHdr` ne mantiene 56; entrambi sono vincolati tramite `assert_size!` a tempo di compilazione.

## Dettaglio della valutazione delle prestazioni

${ ./bench/detail.md }
