# hio_chan

Libreria di canali di hio: lo stesso nucleo di code senza lock offre simultaneamente endpoint bloccanti e endpoint asincroni.

La classe statica è determinata alla creazione del canale; gli endpoint possono cambiare direzione con copia zero. I nodi di attesa per sospensione e risveglio sono fissati nel future o nel frame di stack del chiamante; la ricezione e l'invio ordinari non allocano memoria heap.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Nodi di attesa fissati in stack: `SingleWait` è inline nel nucleo del canale; `WaitNode` è direttamente un campo di `RecvFut` e `SendFut`; sospensione asincrona e blocco condividono la stessa macchina a stati; il percorso di attesa non fa boxing.
- Classi statiche: `spsc`, `mpsc`, `mpmc` selezionano a tempo di compilazione l'implementazione della coda, l'arietà di produzione e consumazione e la tabella di registrazione dell'attesa; `Single` e `Multi` indicano se l'handle può essere clonato e condiviso tra thread.
- Endpoint bloccanti e asincroni interoperabili: le quattro combinazioni di costruzione coprono invio/ricezione bloccante, asincrona e ibrida; `into_async` e `into_blocking` trasferiscono direttamente la proprietà del nucleo senza duplicare i dati.
- Canale one-shot con singola lettura-scrittura atomica: `oneshot` usa i flag di uscita di mittente e ricevente per determinare la proprietà del nucleo; una round completata non richiede operazioni atomiche lato ricevente; `OneshotPool` riusa il nucleo per evitare allocazioni ripetute.
- Broadcast di chiusura: `NullQueue` non trasporta messaggi, diffonde solo la chiusura di tutti i mittenti; `CloseHandle` è clonabile, l'ultimo handle rilasciato o un `close` esplicito sveglia i riceventi.
- Gruppi di attesa compatti: `WaitGroup` impacchetta bit di attesa, conteggio guardie e conteggio proprietari in un singolo word atomico a 64 bit; `guard` e la distruzione della guardia eseguono ciascuna un aggiornamento atomico; `InlineWaitGroup` può essere incorporato direttamente.
- Primitive di instradamento: `Select` registra fino a 64 eventi di arrivo dei canali tramite bitmap; oltre tale limite, parole di overflow vengono collegate in base alle esigenze. Supporta attese bloccanti e asincrone. Quando gli slot attivi sono omogenei, l'intera scansione a turno si completa all'interno della funzione monomorfica. `TypedSelect` fissa il tipo del ricevitore nella firma e a runtime percorre lo stesso instradamento round-robin di `Select`; il parametro di tipo serve solo a rifiutare in fase di compilazione i ricevitori di tipo eterogeneo. `Multiplex` svuota i canali omogenei in base al peso per canale.
- Canali same-thread: `*_local_async` restituisce endpoint `!Send`; il compilatore garantisce che entrambe le estremità restino sullo stesso thread, il nucleo disabilita così tutte le barriere di risveglio cross-core.
- Selezionare il protocollo di risveglio in base alla piattaforma e alla capacità: durante la costruzione degli endpoint cross-thread, il protocollo è determinato da `barrier::light_barrier_free()` e dalla capacità. Su Linux è registrato l'accelerato `membarrier`; su Windows, per endpoint di grande capacità e illimitati si adotta un protocollo asimmetrico basato su «cancello hardware nullo nel percorso caldo + un unico aggiornamento a livello di processo sul lato parcheggiato»; per capacità ridotte (`cap <= ASYNC_SC_MAX_BOUND`, 256) e sulle altre piattaforme si mantiene lo SC simmetrico, cfr. `shared::async_sc_bounded`.
- Integrazione runtime opzionale: abilitando `rt`, il risveglio same-core avviene con coda LIFO a 0 operazioni atomiche, i timeout riutilizzano una ruota di tempismo da 4 KB e un hook a 1 Hz ricupera i blocchi liberi delle code segmentate.

## Gate delle funzionalità

- Costruzione predefinita (nessuna funzionalità): canali, endpoint di blocco e asincroni, instradamento, gruppi di attesa, canali monouso e broadcast di chiusura.
- `rt` (non predefinito): introduce [hio_exec](https://docs.rs/hio_exec); aggiunge agli endpoint asincroni `send_timeout` e `recv_timeout`, nonché `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` e il cancello di risveglio UI.
- `spin-stats` (non predefinito): contatori per selettore per thread (`spin_stat::Stats`, `take` e `record_*`), con inoltro di `hio_queue/spin-stats`; l'instradatore registra per thread il numero di sonde sugli slot. Quando la funzionalità è disattivata di default, il sovraccarico di conteggio è nullo.

Il modulo `rt` è di per sé `pub(crate)` e non è esposto esternamente; una volta abilitato, viene esportato solo `TrimSpare` tramite la radice del crate, mentre la porta di risveglio UI è esportata tramite il modulo `ui_wake` e `ChanUiGate`.

Gli endpoint asincroni non dipendono da `rt`: `send` e `recv` generano future senza boxing; `send_with_timer` e `recv_with_timer` accettano un future di tempismo arbitrario.

## Disposizione dei file

- `src/lib.rs`: dichiarazioni dei moduli, re-esportazione dei tipi di endpoint e errore, nonché i trait unificati `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipi di errore per le operazioni di canale e timeout.
- `src/block_tx.rs`: endpoint di invio bloccanti `Tx`, `MTx` e `WeakTx`.
- `src/block_rx.rs`: endpoint di ricezione bloccanti `Rx`, `MRx`, `WeakRx` e viste iteratore.
- `src/async_tx.rs`: endpoint di invio asincroni `AsyncTx`, `MAsyncTx` e future di invio senza boxing `SendFut`.
- `src/async_rx.rs`: endpoint di ricezione asincroni `AsyncRx`, `MAsyncRx` e future di ricezione senza boxing `RecvFut`.
- `src/local.rs`: endpoint same-thread `LocalTx`, `LocalRx` e future `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: costruttori single producer single consumer, nonché alias di classe `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: costruttore multi-produttore/singolo-consumatore, con alias per le tipologie `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/mpmc.rs`: costruttore multi-produttore/multi-consumatore, con alias per le tipologie `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/flavor.rs`: definizioni di classi statiche `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: nucleo `ChanShared`, che isola coda e contatore di riferimenti freddo su una cache line da 128 byte.
- `src/wait/`: registro di attesa `WaitReg`, nodo di blocco `BlockNode`, nodo asincrono `WaitNode` ancorabile a un `Future` e `SingleWait` inline.
- `src/wait_multi.rs`: tabella di registrazione multi-attesa `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` e `SelectRx`, inclusi i punti di ingresso asincroni e le implementazioni dei slot.
- `src/typed.rs`: l'involucro tipizzato omogeneo `TypedSelect` e `TypedToken` per `Select`, che fissa il ricevitore in fase di compilazione tramite il parametro di tipo.
- `src/sel_state.rs`: bitmap di arrivo senza lock e stato di attesa condivisi tra `Select` e `Multiplex`.
- `src/mux.rs`: svuotamento batch pesato `Multiplex`, `Mux` e `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: canali one-shot `OneshotTx`, `OneshotRx` e pool di nuclei `OneshotPool`.
- `src/null.rs`: coda di broadcast di chiusura a zero buffer `NullQueue` e `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` e `WaitGuard`.
- `src/stream.rs`: ausili di race di tempismo e stati di polling riutilizzabili per `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: modulo privato sotto la feature `rt`, che fornisce `TrimSpare` e gli hook di recupero dei blocchi inattivi; esporta solo `TrimSpare` tramite la radice del crate.
- `src/ui_wake.rs`: `ChanUiGate`, cancello di risveglio unilaterale dell'interfaccia utente sotto la feature `rt`, riutilizza `SleepGate` da [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modulo per il conteggio del selettore per thread sotto la funzionalità `spin-stats` (`Stats`, `take` e `record_*`).
- `examples/basic.rs`: demo completa di routing bloccante e da bloccante ad asincrono.
- `examples/typed_select.rs`: demo di routing bloccante con `TypedSelect` per canali omogenei.
- `examples/mem_audit.rs`: statistiche sulla memoria residente dei canali inattivi, con report di eventi di allocazione in tre fasi: costruzione, singolo invio e dopo svuotamento.

## Utilizzo e interfaccia

Il seguente esempio completo corrisponde a `examples/basic.rs`:

```rust
//! Demo di hio_chan con mix di bloccante e asincrono, routing Select e timeout rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Select MPSC bloccante e multi-canale che attraversa thread di sistema operativo.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Produttore bloccante -> endpoint di ricezione asincrono hio_exec, con timeout su ruota di tempismo da 4 KB.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

La demo produce due righe in output: `blocking select received: ["alpha", "beta"]` (l'ordine dipende dall'alternanza dei due thread producer) e `hybrid async value: 42`. La seconda parte richiede l'abilitazione della funzionalità `rt`.

### Costruttori

`hio_chan::spsc`, `mpsc`, `mpmc` esportano ciascuno le seguenti funzioni:

- `bounded_block(cap)`: anello limitato, endpoint di invio bloccante e endpoint di ricezione bloccante.
- `bounded_async(cap)`: anello limitato, endpoint di invio asincrono e endpoint di ricezione asincrono.
- `bounded_block_async(cap)`: anello limitato, endpoint di invio bloccante e endpoint di ricezione asincrono.
- `bounded_async_block(cap)`: anello limitato, endpoint di invio asincrono e endpoint di ricezione bloccante.
- `one_block()`, `one_async()`: coda di handover con capacità 1.
- `unbounded_block()`, `unbounded_async()`: coda segmentata illimitata.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variante globale FIFO della coda segmentata illimitata (`SegFifo`), che garantisce l'ordine di ricezione tra tutti i produttori e dopo lo spostamento di handle tra thread, a costo di una riga di ticket condivisa tra più produttori. Disponibile sia in `mpmc` che in `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canali same-thread per `spsc` e `mpsc`, restituiscono `LocalTx` e `LocalRx`.
- `mpsc` e `mpmc` offrono inoltre `null_block()`, `null_async()`: canali di broadcast di chiusura, restituiscono `CloseHandle` e l'endpoint di ricezione.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` e `new::<F, S, R>()`: costruiscono le estremità da un `Flavor` personalizzato; `build_sc` impone il protocollo di risveglio su entrambe le estremità.

I costruttori restituiscono alias per coppie di estremità: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` e `AsyncBlockPair<F>`; `spsc` e `mpsc` dispongono inoltre di `LocalPair<F>` per lo stesso thread.

Il `Seg` di `mpsc::unbounded_block()`, `mpsc::unbounded_async()` e `mpsc::unbounded_local_async()` è una coda illimitata partizionata per thread di produzione: l'invio all'interno dello stesso thread producer è strettamente FIFO, ma non c'è garanzia d'ordine tra produttori diversi. La partizione è basata sul thread, non sull'handle di invio; di conseguenza, spostato un handle `MTx` o `MAsyncTx` su un altro thread, i messaggi precedentemente inviati da quel handle potrebbero essere ricevuti dopo quelli emessi dal nuovo thread. Se è necessario mantenere l'ordine di un singolo handle anche dopo lo spostamento tra thread, vincolare l'handle a un thread per l'invio oppure sincronizzare l'invio manualmente.

Per un ordine globale usare `mpsc::unbounded_block_fifo()` o `mpsc::unbounded_async_fifo()` (`SegFifo`): mantiene una singola catena di ticket, i riceventi vedono i messaggi di tutti i produttori nell'ordine di invio e lo spostamento di handle tra thread non disturba l'ordine; il prezzo è che ogni messaggio di ogni producer compete per la stessa cache line di ticket, riducendo il throughput al crescere del numero di produttori. Se la priorità è il throughput e basta l'ordine intra-thread, usare il `Seg` predefinito.

Il `Seg` di `mpmc::unbounded_block()` e `mpmc::unbounded_async()` è anch'esso partizionato per thread di produzione: 16 corsie indipendenti `MpmcSeg` gestiscono ciascuna più produttori e più consumatori, i consumatori scanzano in round-robin tra le corsie. FIFO all'interno dello stesso thread producer, nessun ordine tra produttori diversi; l'effetto dello spostamento di handle tra thread è lo stesso di `mpsc`. Per ordine di singolo handle cross-thread o ordine globale di ticket usare `mpmc::unbounded_block_fifo()` e `mpmc::unbounded_async_fifo()` (`SegFifo`), che torna a una singola catena `tail`/`head`, a costo che tutti i thread competono per la stessa riga di ticket.

Le 16 corsie dei due `Seg` predefiniti sono installate on-demand, ciascuna cache solo 1/2 blocchi spare; un canale vuoto occupa circa 1,2 KB (MPSC) e 0,9 KB (MPMC) in memoria residente, `SegFifo` a corsia singola circa 2,0 KB e 1,4 KB (payload `u64`). Le corsie non utilizzate non allocano blocchi di messaggi; ogni corsia producer installa il guscio e alloca il primo blocco solo al primo invio (con `u64`: guscio 512 byte, blocco 2072/1024 byte); i consumatori scansionano la bitmap `used`, un singolo producer su corsia ad alto numero viene comunque rilevato in un solo probe. Con molti canali e pochi thread di invio, preferire `Ring` o `SegFifo`.

### Endpoint bloccanti

`Tx`, `MTx` mettono a disposizione `try_send`, `send`, `send_timeout`, `send_batch` e `send_batch_vec`; `Rx`, `MRx` mettono a disposizione `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Entrambe le estremità offrono `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` per lo stato; `into_async` converte in endpoint asincrono. `downgrade` di `MTx` e `MRx` produce `WeakTx`, `WeakRx`; gli handle deboli non estendono la vita del canale.

### Endpoint asincroni

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` mettono a disposizione `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, nonché `send_with_timer` e `recv_with_timer`. Con `rt` abilitata, sono disponibili inoltre `send_timeout`, `recv_timeout`, `bind_ui_wake` e `register_reclaim`. Il `downgrade` di `MAsyncTx` e `MAsyncRx` restituisce `WeakAsyncTx` e `WeakAsyncRx`; gli handle deboli non estendono la durata del canale.

`AsyncTx` e `AsyncRx` utilizzano un registro con un unico slot di attesa; `send`, `recv` e le relative varianti temporizzate prendono in prestito in modo esclusivo `&mut self`, per cui sullo stesso endpoint può esserci al massimo un future in sospeso; `MAsyncTx` e `MAsyncRx` utilizzano un registro con attese multiple, ma mantengono `&self` e consentono attese concorrenti.

`AsyncStream` e `AsyncSink`, al momento della costruzione, prendono in prestito in modo esclusivo rispettivamente `AsyncRx` e `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), conservando lo stato dei future tra un ciclo di polling e l'altro per consentire al ciclo `select` di interrogare ripetutamente invii e ricezioni.

### Canali same-thread

Quando entrambe le estremità operano sullo stesso thread, le barriere del protocollo di risveglio sono solo un costo. Costruttori come `spsc::bounded_local_async`, `mpsc::bounded_local_async` restituiscono `LocalTx`, `LocalRx`; il loro `PhantomData<Rc<()>>` rende endpoint e future prodotti da `send`, `recv` tutti `!Send`: il compilatore rifiuta lo spostamento cross-thread, e il nucleo salta `sc_fence`, `light_barrier` e le barriere del bordo di stallo.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Stesso thread: invio e ricezione non bloccanti diretti; in esecuzione alternata non si sospende mai.
tx.try_send(1).expect("slot disponibile");
assert_eq!(rx.try_recv().expect("in coda"), 1);

// Anello pieno: il future di send registra un risveglio, in attesa che l'altro lato nello stesso thread sguernisca.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` offre `try_send`, `send`, `try_send_batch` e query di stato; `LocalRx` offre `try_recv`, `recv`, `try_recv_batch` e query di stato. Il `LocalTx` di `mpsc` è clonabile nello stesso thread; quello di `spsc` non lo è.

Gli endpoint same-thread non offrono invio/ricezione bloccanti, `into_blocking`, handle deboli, registrazione `Select` né `register_reclaim`: queste interfacce trasferirebbero il nucleo a un altro thread o introdurrebbero un confine cross-thread, in conflitto con la premessa di assenza di barriere.

### Protocollo di risveglio

Per gli endpoint inter-thread esistono due percorsi di chiusura tramite archi di Dekker; al momento della costruzione se ne sceglie uno in base alla piattaforma e alla capacità (`shared::async_sc` / `shared::async_sc_bounded`); gli endpoint bloccanti e quelli asincroni seguono la stessa regola, mentre solo le costruzioni miste fissano l'endpoint bloccante su quello asimmetrico:

- Asimmetrico: sul percorso caldo il producer esegue solo `light_barrier`; su Linux con `MEMBARRIER_CMD_PRIVATE_EXPEDITED` registrato (o Windows) equivale a `compiler_fence`, cioè zero barriere hardware per messaggio; il lato di stallo paga una singola `heavy_barrier` a livello di processo (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC simmetrico: entrambe le estremità eseguono una `fence(SeqCst)` tra pubblicazione e rilevamento, circa 7,5 ns per messaggio, ma lo stallo non richiede refresh a livello di processo.

Lo schema asimmetrico risparmia due fence per messaggio; il costo si paga solo quando si parcheggia davvero. Con una bassa frequenza di parcheggio è più veloce (negli scenari di throughput, −25% −44%), ma con parcheggi intensivi perde invece, risultando 1,5–1,6 volte più lento (nel pattern ping-pong con capacità 1). Il valore predefinito per gli endpoint con capacità limitata è quindi: `cap <= ASYNC_SC_MAX_BOUND` (256) usa SC, mentre `cap > 256` e gli endpoint senza limite usano il protocollo asimmetrico predefinito della piattaforma; in `Multiplex`, ogni flusso sceglie il protocollo in base alla propria capacità. Gli scenari `chan/rt_*_park` includono righe di confronto `_asym`, quelli `chan/rt_*_b100` righe di confronto `_sc`, e `./tool/benchGuard.js` usa i loro rapporti mediani per garantire il rispetto di questa regola su entrambi i fronti.

### Routing

`Select::new(mode)` crea un selettore; `add` restituisce `Result<usize, SelectError>` e, in caso di successo, riporta il numero dello slot; `remove` annulla la registrazione, mentre `active_cnt` conta i canali registrati. Per lo stesso endpoint di ricezione, un selettore può occupare al massimo uno slot; un endpoint di ricezione a attesa singola (SPSC/MPSC) può essere associato a un solo selettore alla volta. Violare uno qualsiasi di questi vincoli restituisce `SelectError::AlreadySelected`, mantenendo invariata l'associazione preesistente. Gli endpoint di ricezione a attese multiple (MPMC) possono essere condivisi da più selettori. Un selettore può registrare al massimo `sel_state::SLOT_CAP` slot; superato questo limite, `add` restituisce `SelectError::Full`. Una chiamata `add` rifiutata non modifica il bitmap dei canali pronti e il costo di registrazione non dipende dal numero di canali già registrati.

L'attesa bloccante usa `try_select`, `select`, `select_timeout`; l'attesa asincrona usa `select_async`, `select_with_timer`, e `select_timeout_async` (con `rt`) riusa la ruota di tempismo. `Rr`, `Rand`, `Bias` di `SelectMode` determinano l'ordine di scansione quando più canali sono pronti simultaneamente.

`SelectToken::slot_idx` restituisce il numero di slot; `recv` estrae il messaggio dal ricevente corrispondente; se il token viene distrutto senza essere consumato, lo slot prenotato viene rilasciato.

`state` restituisce il `sel_state::SelState` condiviso tra il selettore e i vari canali; altri thread possono utilizzarlo per osservare lo stato di attesa (`is_waiting_sc`), poiché il selettore stesso non è condiviso tra thread.

Quando più endpoint di ricezione sono dello stesso tipo, è possibile usare `TypedSelect`: esso fissa il tipo di ricezione nella firma e, a runtime, esegue un `Select` con `SelectMode::Rr`; slot, bitmap, scansione tra tipi omogenei e protocollo di risveglio rimangono identici. Il parametro di tipo serve solo a rifiutare a compilazione endpoint di ricezione eterogenei. L'interfaccia è identica a quella di `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; con `rt` è disponibile anche `select_timeout_async`. `TypedToken::slot_idx` restituisce l'indice dello slot, mentre `recv(&R)` recupera il messaggio.

La seguente demo corrisponde a `examples/typed_select.rs`:

```rust
//! Esempio di utilizzo di `TypedSelect` con tipo fisso su canali della stessa categoria.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` crea un multiplexor a più stream isomorfi; `bounded_tx`, `bounded_tx_with_weight` agganciano endpoint di invio e restituiscono `MTx`. Lo svuotamento bloccante usa `try_recv`, `recv`, `recv_timeout`; quello asincrono usa `recv_async`, `recv_with_timer`, e `recv_timeout_async` (con `rt`) riusa la ruota di tempismo. Ogni canale per round svuota al massimo `weight` messaggi; `DEFAULT_WEIGHT` è 128.

### Canali one-shot

`oneshot::channel()` restituisce `(OneshotTx, OneshotRx)`. Il metodo `send(self, val)` sul mittente può essere chiamato una sola volta; il ricevitore legge in blocco tramite `try_recv`, `recv` e `recv_timeout`, oppure può essere usato direttamente come `Future` oppure chiamare `recv_with_timer` per l'attesa asincrona. Con `rt` abilitato sono disponibili `recv_timeout_async` e `bind_ui_wake`.

`OneshotPool::new(cap)` mette in cache al massimo `cap` nuclei; `channel()` ne preleva uno e lo restituisce a fine uso; le richieste successive riusano preferibilmente i nuclei in cache.

### Broadcast di chiusura

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` restituiscono `CloseHandle` e l'endpoint di ricezione.

`CloseHandle` è clonabile; `tx_cnt` restituisce il numero di handle rimanenti, mentre `close` consuma esplicitamente l'handle corrente; `is_closed` sull'handle di invio indica se tutti gli endpoint di ricezione sono stati chiusi. Quando viene rilasciato l'ultimo handle, `recv` sull'endpoint di ricezione restituisce un errore di chiusura.

### Gruppi di attesa

`WaitGroup::new`, `with_data` e `with_threshold` creano un gruppo di attesa; `guard` genera un `WaitGuard`, il cui distruttore decrementa il contatore; `set_threshold` regola dinamicamente la soglia di risveglio; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` e `wait_async` servono per interrogare e attendere. Con `rt` abilitato è disponibile anche `bind_ui_wake`.

`InlineWaitGroup` specifica la soglia tramite generico costante; offre `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` e può essere incorporato direttamente in una struct.

### Misurazione della memoria

`examples/mem_audit.rs` installa un allocatore con contatore e stampa per ogni tipo di canale tre eventi di allocazione heap precisi: dopo la costruzione, dopo un singolo invio di messaggio, e i blocchi spare ancora detenuti dopo lo svuotamento.

```sh
cargo run -p hio_chan --example mem_audit
```

Le parti inline sono stampate separatamente tramite `size_of`. Anelli limitati e blocchi di messaggi sono prevalentemente in heap; handle e array di corsie partizionate sono prevalentemente inline.

### Operazioni unificate e errori

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permettono al codice generico di trattare endpoint omogenei in modo unificato.

Gli errori sono distinti per operazione: `TrySendErr` ha `Full`, `Closed`; `SendErr` indica tutti i riceventi chiusi; `SendTimeoutErr` ha `Timeout`, `Closed`; `TryRecvErr` ha `Empty`, `Closed`; `RecvErr` indica tutti i mittenti chiusi; `RecvTimeoutErr` ha `Timeout`, `Closed`. In caso di errore di invio fallito, il messaggio è recuperabile tramite `into_inner`.

## Dettagli delle valutazioni delle prestazioni

${ ./bench/detail.md }
