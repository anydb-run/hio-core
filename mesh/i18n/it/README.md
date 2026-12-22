# hio_mesh

Livello di comunicazione inter-core per il runtime hio, destinato a runtime multicore a memoria condivisa con thread vincolati. Per ogni coppia di core mantiene un canale uniproduttore-uniconsumatore orientato, per ogni core una cassetta di ricezione in cui un produttore esterno può scrivere in modo concorrente, e utilizza l'orlo del sonno per coordinare il risveglio inter-core.

Sopra i canali e le inbox vengono forniti tre sottosistemi: `SockDispatcher` distribuisce i socket non associati ricevuti dal lato di ascolto tra i vari core in base al carico; `SpawnHub` crea le inbox per core e le suddivide in worker e client, `SpawnClient::spawn_on` consegna i future `!Send` al core specificato per l'esecuzione; `Sharded<T>` mantiene un'istanza del servizio `!Send` per ogni core su un thread dedicato e fornisce un punto d'accesso per le chiamate inter-core. `Sharded` utilizza direttamente i `SpawnInbox` e gli slot di risveglio `WakeSlot` interni a ciascuna partizione, senza passare per `SpawnHub` o `WakeMatrix`. Questi percorsi trasferiscono esclusivamente la proprietà, senza condividere lo stato dei task.

## Caratteristiche principali

- Matrice SPSC orientata a allocazione pigra: `MeshSpscMatrix::new(core_cnt, ring_cap)` alloca solo `core_cnt²` testate `CachePad<LazySpscRing<T>>`, gli array di slot vengono allocati alla prima scrittura. Coppie orientate che non comunicano e diagonali non utilizzate non occupano memoria di slot. `CachePad` è allineato a 128 byte su x86_64 e aarch64, coppie orientate adiacenti non contendono sulla stessa cache line. La matrice è `!Sync`, `split` estrae un `CoreEndpoint` univoco per core; gli endpoint sono `Send` ma `!Sync`, garantendo un solo thread producer e un solo thread consumer per ogni ring.
- Inbox MPSC segmentate senza incapsulamento: `MpscInbox<T>` memorizza direttamente i valori tramite `hio_queue::MpscSeg<T>`, senza alcuna allocazione prima della prima enucleazione. In condizioni di traffico stabile, i blocchi da 64 slot vengono riutilizzati mantenendone due di riserva, eliminando l'incapsulamento per ciascun messaggio. L'enucleazione esegue prima `pending_cnt.fetch_add(1, Release)` e poi scrive il valore; la riesecuzione al limite del sonno non omette gli elementi in fase di pubblicazione. `try_pop` esegue `fetch_sub(1, Release)` dopo l'estrazione e, incontrando un elemento già posizionato ma non ancora pubblicato, si ritira invece di girare a vuoto; `trim_spare` può restituire i blocchi di riserva. Gli handle di produzione `MpscPush<'_, T>` e `InboxTx<T>` implementano `Sync` per consentire a più produttori di scrivere in condivisione; `InboxRx<T>` e `MpscInbox` offrono `recv_async` e `drain_async` senza polling tramite lo slot di risveglio a un byte e senza lock `InboxWaker`.
- Risveglio per orlo del sonno: `CoreWakeGate<R>` coordina i due lati con quattro stati: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; la macchina a stati riusa `hio_queue::SleepGate`, chiudendo lo stesso orlo di Dekker con l'esecutore e gli altri componenti hio. Il produttore pubblica prima il messaggio, esegue `light_barrier` e poi legge lo stato; solo l'orlo stretto `CORE_SLEEPING -> CORE_PENDING` invoca `RemoteWake` per entrare nel kernel, e il backend imposta `CORE_NOTIFIED` solo dopo averlo accettato. Un produttore che incontra `CORE_PENDING` attende che il claim si risolta, non trattando un claim non consegnato come già notificato; in caso di fallimento del risveglio l'orlo viene ripristinato a `CORE_SLEEPING` e il prossimo produttore (o il retry del chiamante) reinizierà il risveglio. Il consumatore `prepare_sleep` entra prima nello stato di sonno (questa operazione include un flush dei buffer di scrittura a livello di processo), poi riesamina la coda; solo in assenza effettiva di lavoro è consentito il park; dopo il ritorno dal park si chiama `finish_sleep`. `WakeMatrix<R>` mantiene una gate allineata a riga di cache indipendente per ogni core, costruibile in modo autonomo con `new` o condivisa con l'esecutore tramite `new_with_state` sullo stesso `CoreState`.
- Esecuzione remota di future `!Send`: i vincoli di `SpawnClient::spawn_on` sono `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`, poiché l'ambiente della closure e il risultato devono attraversare i thread. Il future costruito dalla closure all'interno del core di destinazione può essere `!Send` e detenere `Rc`, `Cell` o `RefCell`. Una volta che il thread del core di destinazione entra in `CoreContext`, esegue la closure e pianifica il future tramite `try_spawn_local`; i panic vengono intercettati e convertiti in `MeshError::TaskPanicked`. Il risultato viene restituito tramite `RemoteJoinHandle<T>`, un canale senza lock a valore singolo basato su `hio_queue::Oneshot`; quando il core di destinazione pubblica il risultato non acquisisce alcun lock, consentendo di attendere dal core originale, da un terzo core o da un esecutore esterno. Scartare l'handle interrompe solo l'attesa, senza annullare il task. Il task viene prima enucleato e poi risvegliato; per questo `spawn_on` restituisce `(RemoteJoinHandle<T>, Result<()>)`: il livello esterno indica solo che il task non è stato enucleato, mentre quello interno riporta l'esito del risveglio del task già enucleato. In caso di fallimento del risveglio viene restituito `MeshError::WakeFailed`; il task rimane nell'inbox e l'handle resta valido. Il chiamante può riprovare il risveglio con `SpawnClient::notify` e poi attendere normalmente l'handle per ottenere il risultato, senza doverlo consegnare nuovamente né rischiare di perderlo.
- Contenitore a partizioni simmetriche: `Sharded<T>` costruisce un'istanza del servizio `!Send` per ogni core su un thread dedicato; `invoke_on` / `invoke_on_all` / `map_reduce` effettuano chiamate inter-core e aggregano i risultati; `stop` prima svuota i task e poi li recupera uno per uno. `invoke_on` invia un solo risveglio: dopo che il task è stato scritto nell'`SpawnInbox` della partizione, il risvegliatore radice della partizione segna contemporaneamente il Future di destinazione e risveglia il ciclo. Il ciclo della partizione e il segnale di arresto condividono lo stesso slot di risveglio interno senza lock `WakeSlot`; quando si sostituisce il vecchio risvegliatore, la vecchia scatola viene semplicemente aggiunta alla lista di ritiro e rilasciata al momento della distruzione dello slot. L'avvio avviene in tre livelli: `start_with` parte con un parametro unitario, `start_with_arg` accetta un parametro per ogni core, `start_with_enter` installa, una volta creato il driver, un guard di ingresso che sopravvive fino all'uscita insieme al thread di lavoro, sovrascrivendo `init` e tutte le chiamate; `start_with_enter_tick` fa sì che l'esecutore della partizione utilizzi la stessa scala temporale del timer in uso al momento della chiamata. `core_cnt`, `stop` e `stop_blocking` interrogano rispettivamente il numero di partizioni e avviano la chiusura asincrona o sincrona.
- Distribuzione dei socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fissa il numero di core, la capacità dell'anello, la matrice di risveglio e la politica di selezione; `split` restituisce per ogni core un `SockCorePort`, un `Arc<CoreLoadTable>` condiviso e un `Arc<WakeMatrix<R>>`. `CoreLoadTable` contiene per ogni core un `AtomicU32` allineato a una riga di cache; `SelectPolicy::PowerOfTwo` esegue solo due letture rilassate e seleziona il target in tempo costante, `RoundRobin` utilizza un cursore privato per ogni porta, `LeastLoaded` esegue una scansione lineare. La sorgente casuale è `fastrand::Rng` e il seed è fornito dal chiamante. Ad ogni distribuzione, `OwnedConnGuard::acquire` occupa prima lo slot di carico di destinazione; in caso di anello pieno, annullamento o chiusura, il rollback avviene automaticamente con la distruzione della busta. Il core di destinazione ottiene un `AdoptedSock<S>` tramite `try_recv_from` o `drain_inbox`; il conteggio del carico rimane attivo finché il socket esiste e, dopo il rilascio da parte del guard, decrementa di uno il conteggio di quel core, azzerandolo in assenza di altre connessioni. `dispatch_to` consegna direttamente al core specificato, mentre `try_recv_envelope_from` restituisce una `SockEnvelope<S>` con il relativo guard; `new_from_remote_li` crea direttamente un distributore utilizzando gli handle di risveglio per core, mentre `load_table` / `wake_gate` / `has_pending` permettono ai thread di lavoro di effettuare interrogazioni.

## Layout dei file

- `src/lib.rs`: dichiarazioni dei moduli, re-export alla radice crate, documentazione a livello crate e vincoli lint globali.
- `src/error.rs`: rami di fallimento di `MeshError` e alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e handle del producer `MpscPush`.
- `src/wake.rs`: orlo a quattro stati di `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` e `RemoteJoinHandle` basato su `hio_queue::Oneshot`.
- `src/sharded/`: contenitore a partizioni simmetriche `Sharded<T>`, che include le inbox per ogni partizione, gli slot di risveglio, il handshake di avvio, i segnali di arresto e il ciclo di vita dei thread di lavoro; il limite inferiore dello stack dei thread di lavoro è coerente con quello del runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dimostrazione completa di esecuzione remota di future `!Send` e distribuzione socket per core.

## Utilizzo e interfaccia

Il seguente esempio completo ed eseguibile corrisponde a `examples/spawn_dispatch.rs`:

```rust
//! Esegue future `!Send` sui core di lavoro e distribuisce i socket tra i core della mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Riceve un core di lavoro derivato da remoto.
const SPAWN_CORE: usize = 0;

/// Numero di socket da passare al dispatcher.
const CONN_CNT: usize = 16;

/// Numero di core coperti dal dispatcher.
const CORE_CNT: usize = 3;

/// Capacità dell'anello: ogni socket distribuito può essere accolto, senza rollback per coda piena.
const RING_CAP: usize = CONN_CNT;

/// Budget di job e task gestiti dal thread worker a ogni round.
const BUDGET: usize = 32;

/// Socket lineare simulato: non è `Copy`, quindi viene mosso alla distribuzione come un descrittore reale.
struct MockUnboundSock {
  /// Identificatore univoco al posto del file descriptor.
  fd_id: usize,
}

/// Indirizzo del peer deterministico derivato dall'identificatore del socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle di risveglio supportato da un canale illimitato.
///
/// Un risveglio emesso tra il ri-esame del sonno e il park resta in coda, quindi
/// il thread worker non bloccherà su una notifica già avvenuta.
#[derive(Clone)]
struct ParkWake {
  /// Risveglia il thread worker in park.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea il ricevitore detenuto dal thread worker e l'handle corrispondente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un handle per un core che non va mai in park.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Waker per task locali che sblocca il park del thread in attesa.
struct ThreadWake {
  /// Thread bloccato in `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Guida `fut` sul thread chiamante fino al completamento.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Svuota i job derivati e i task locali di un singolo core finché `stop` non è impostato.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` esegue prima i job in coda, poi sotto la barriera completa della sleep gate
    // riesamina la cassetta di ricezione e le code locali, e solo poi consente il park.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Esegue un future `!Send` su `SPAWN_CORE` e attende il risultato.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Il livello interno riporta l'esito del risveglio del task già enucleato; anche se è necessario riprovare il risveglio, l'handle rimane valido.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Due variabili locali `Rc<Cell>` rendono questo future `!Send`; entrambe vengono
      // create e usate solo sul core worker, mai sul thread chiamante.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Rilascia il thread worker in park affinché il suo loop osservi il flag di stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuisce socket simulati con selezione casuale a due passi e verifica il rilascio del carico.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Il core 0 fa da accettatore: ogni socket viene scelto da una selezione casuale a due passi
  // e mosso tramite l'anello orientato del core di destinazione.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Ogni port svuota i socket destinati al proprio core.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Abbandonare i socket accettati rilascia tutte le guard e riporta la tabella di carico a zero.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Contesto di progettazione

La comunicazione inter-core ha due approcci comuni: condividere una coda globale oppure creare canali indipendenti per ciascuna coppia di core. La coda globale richiede sincronizzazione globale, con contenzione crescente all'aumentare dei core; i canali indipendenti limitano la contenzione a una coppia, ma la memoria degli slot per `core_cnt²` anelli può superare di gran lunga il volume di comunicazione effettivo. `hio_mesh` mantiene la proprietà senza lock dei canali indipendenti, rimandando l'allocazione degli slot alla prima scrittura: il costo fisso è solo di `core_cnt²` testine di anello e `core_cnt` gate di risveglio, mentre il costo effettivo cresce con le coppie attive. Le coppie di core inattive non allocano slot né generano contenzione di riga di cache.

Il design dell'orlo del sonno risponde all'asimmetria di costi tra i due lati. Il produttore esegue una sola `light_barrier` e una sola lettura di stato per messaggio; un target in `CORE_RUNNING` o `CORE_NOTIFIED` non genera chiamate di sistema. Il consumatore esegue una sola `heavy_barrier` per park e usa il ri-esame della coda dopo l'ingresso nello stato di sonno per chiudere la finestra di wake-up perso. Solo il produttore che claima da `CORE_SLEEPING` a `CORE_PENDING` invoca il risveglio del backend, che pubblica `CORE_NOTIFIED` solo dopo averlo accettato; in caso di fallimento si ripristina `CORE_SLEEPING` e le notifiche dei produttori successivi reiniziano il risveglio. Un produttore che incontra un claim `CORE_PENDING` in corso attende la sua risoluzione prima di decidere, evitando così un orlo in cui un claim già fatto ma mai consegnato viene trattato come notificato. Le gate occupano righe di cache indipendenti per core: una notifica di un produttore non invalida lo stato di sonno dei core adiacenti.

La collocazione socket usa una selezione casuale di secondo ordine: a ogni lettura si leggono solo i contatori relaxed di due core e si sceglie quello meno carico, senza lock globali né snapshot atomico di tutti i core. I contatori di `CoreLoadTable` sono indipendenti, il risultato della selezione è solo un hint di placement non un punto di sincronizzazione; la correttezza reale è garantita da `OwnedConnGuard`, ring pieno, cancellazione e chiusura vengono rollback con precisione alla distruttione della busta. Lo stato del selettore resta sul core locale insieme al port, `PowerOfTwo` e `RoundRobin` sono a tempo costante, `LeastLoaded` è una scansione lineare.
