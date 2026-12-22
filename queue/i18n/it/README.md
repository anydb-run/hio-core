# hio_queue

Componenti lock-free per code e memoria condivisa interprocesso del runtime hio. Offre anelli con capacità limitata, passaggi one-shot con capacità 1, code segmentate illimitate, nonché anelli e slab a pagine su mappatura di memoria condivisa. Il lato del risveglio fornisce flag a tre stati, backoff sensibile alla topologia, attese per indirizzo in-processo, e driver futex e wait-on-address interprocesso.

Le code utilizzano esclusivamente operazioni atomiche; il parcheggio e il risveglio si avvalgono delle syscall della piattaforma, con fallback a una tabella di bucket di variabili di condizione in-processo sui sistemi sprovvisti di primitive per l'attesa per indirizzo. Gli anelli, le code a slot singolo e le code segmentate in-processo convergono tutte sull'interfaccia `RawQueue`, in modo che la logica di selezione e di attesa non debba distinguere il tipo specifico di coda.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Isolamento delle linee di cache: `CachePad` si allinea alla linea di cache dell’architettura di destinazione (128 byte per x86_64, aarch64, arm64ec e powerpc64), mentre i cursori di produttore e consumatore risiedono su linee diverse, evitando il false sharing.
- Anelli limitati: gli array di slot di `SpscRing`, `MpscRing` e `MpmcRing` sono disposti in base alla capacità logica, i numeri di ticket saltano le posizioni finali inutilizzate di ogni giro e i produttori non leggono il cursore del consumatore sul percorso veloce. `SpscRing` e `LazySpscRing` supportano inserimenti ed estrazioni in batch, mentre `MpscRing` supporta le estrazioni in batch; `LazySpscRing` non alloca memoria per gli slot prima della prima scrittura.
- Handoff a slot singolo: `OneSpsc` utilizza un singolo slot e una parola di stato atomica, mentre `OneMpsc` e `OneMpmc` utilizzano due slot e numeri di ticket; la capacità logica è fissa a 1, lo storage è inline e non viene allocata memoria sullo heap.
- Code segmentate: `SpscSeg`, `MpscSeg`, `MpmcSeg` non hanno limite di capacità; i messaggi sono organizzati a blocchi e i blocchi interamente letti vengono immessi nel pool di riserva, evitando chiamate ripetute all'allocatore in regime stazionario.

  Ogni slot all'interno di un blocco possiede gli stati `WRITE`, `READ`, `DESTROY`; l'ultimo lettore a completare la lettura recupera l'intero blocco.

  I produttori si assegnano un numero di ticket tramite CAS; il produttore che si aggiudica l'ultimo slot disponibile del blocco installa il blocco successivo prima di scrivere il valore, così il consumatore non salta un blocco già recuperato quando cerca il blocco successivo.

  I consumatori di `MpscSeg` leggono solo gli slot già pubblicati; i consumatori di `MpmcSeg` si assegnano prima un ticket, quindi attendono che il produttore corrispondente vi scriva il valore.

  Per l'MPMC illimitato esiste anche `MpmcShardSeg`, che suddivide il flusso per thread di produzione: ogni corsia è una coda segmentata indipendente, ciascuna con il proprio protocollo di recupero completo; produttori e consumatori non contendono più per la stessa riga di ticket, e i consumatori scansionano solo le corsie utilizzate in base alla bitmap `used`.

  Le corsie vengono installate al bisogno e ciascuna mantiene in cache un piccolo numero di blocchi di riserva; le corsie non utilizzate non allocano blocchi di messaggi.
- Flag di risveglio: `AwakeFlag` mantiene i tre stati `IDLE`, `NOTIFIED` e `AWAKE`; `mark_notified` restituisce immediatamente se la destinazione è già sveglia. Se rileva che il risveglio di un altro soggetto è ancora in corso, attende prima che il reclamo giunga a conclusione; in caso di revoca, reclama nuovamente ed esegue la chiamata di sistema. `reset_to_idle` restituisce i risvegli in competizione con l’ingresso in sospensione, evitando che vadano perduti.
- Porta di sospensione unificata: `SleepGate` riunisce in un unico punto lo stato del gate, il padding della linea di cache e l’abbinamento `light_barrier` / `heavy_barrier`, per l’uso condiviso da selettori, nucleo del runtime e cicli UI. Gli stati sono `IDLE`, `ARMED`, `PENDING` e `SIGNALED`: dopo il reclamo ci si ferma inizialmente in `PENDING`; solo un risveglio riuscito imposta `SIGNALED`, mentre un fallimento riporta lo stato ad `ARMED`. Chi osserva un reclamo in corso ne attende quindi la conclusione, invece di considerare notificato un risveglio non ancora consegnato. In caso di risveglio non riuscito, `AwakeFlag` revoca il bit `NOTIFIED`, impedendo che il proprio contrassegno precedente ostacoli i tentativi successivi.
- Passaggio one-shot: `oneshot` pubblica il valore e il risveglio con una singola `fetch_or`; il ricevente può prelevarlo con una sola lettura. I waker asincroni sono memorizzati inline e non vengono clonati al polling ripetuto; sono supportati polling asincrono, ricezione non bloccante, annullamento da parte del ricevente e chiusura basata su drop.
- Backoff e parcheggio: `Backoff` e `BackoffCfg` avanzano secondo un budget a due livelli, spin e yield; i valori predefiniti sono scelti in base all’architettura e al numero di CPU disponibili, mentre `set_cfg` consente di sovrascrivere la configurazione globale. Il modulo `park` fornisce `wait`, `wait_timeout`, `wake_one` e `wake_all` intra-processo, nonché `Doorbell`, abbinato a una barriera asimmetrica.
- Interfaccia di coda di basso livello: `RawQueue` uniforma inserimento, estrazione e interrogazione di lunghezza e capacità; `RawSelectQueue` utilizza `try_select` per ottenere un token e `read_token` per spostare gli elementi, mentre le implementazioni MPMC riservano lo slot durante la fase di select.
- Il fingerprint del layout dell’intestazione della memoria condivisa è calcolato localmente con FNV-1a; gli anelli e gli slab condivisi non utilizzano librerie di hash. `ihash` è impiegato esclusivamente per la cache della tabella di attesa dei semafori con nome su Windows.
- Attesa interprocesso: `OsSharedPark` implementa `SharedPark` di [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); su macOS utilizza `os_sync_wait_on_address`, su Linux impiega `FUTEX_WAIT_BITSET` con timeout su clock monotono. `ShmParkTable` e `ShmParkCtx` collocano la tabella dei conteggi delle attese nella mappatura condivisa e calcolano gli offset rispetto all'indirizzo base della mappatura.
- Anelli e slab in memoria condivisa: `ShmSpscRing` e `ShmMpscRing` rappresentano i puntatori interni come offset in byte rispetto all’indirizzo di base del mapping, consentendo il collegamento a indirizzi virtuali differenti in processi differenti; `ShmPagedSlab` utilizza pagine fisse, bitmap e seqlock generazionali per fornire letture di snapshot.

## Attivazione tramite feature

- `default`: abilita contemporaneamente `std` e `shm`.
- `std`: abilita di conseguenza `hio_trait/std`, `thiserror?/std`, `libc` e, solo per i target Windows, `ihash`. Aggiunge attese per indirizzo in-processo e doorbell (`park`, `Doorbell`, `OsSharedPark`), il passaggio one-shot `oneshot`, la conversione da `ShmError` a `std::io::Error` e una configurazione del backoff basata sul numero di CPU; la tabella di attesa per i semafori nominati su Windows utilizza `ihash`.
- `shm`: introduce `thiserror`. Aggiunge `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` e `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: abilita di conseguenza `std`. Aggiunge contatori thread-local per il backoff e le letture in corso (`spin_stat::Stats`, `take` e `record_*`), per consentire agli strumenti di misurazione di attribuire le attese ai singoli thread; i contatori del selettore si trovano in `hio_chan::spin_stat`. Disabilitato per impostazione predefinita; una volta abilitato, ogni passo di backoff aggiunge alcune istruzioni.

Disabilitando `std` (`--no-default-features`), l'intero pacchetto viene compilato con `#![no_std]` + `alloc`: anelli, code a slot singolo e code segmentate in-processo, `Backoff`, `AwakeFlag` e `ShmParkTable`/`ShmParkCtx` rimangono disponibili; la fase di cessione del backoff degrada a `core::hint::spin_loop()` e le barriere utilizzano fence hardware puri. `park`, `Doorbell`, `OsSharedPark` e la conversione a `std::io::Error` vengono rimossi. Disabilitando inoltre `shm`, vengono rimossi anche anelli in memoria condivisa, slab in memoria condivisa, `ShmError` e la dipendenza da `thiserror`; in questa configurazione l'albero delle dipendenze non contiene `std`, `libc` né `windows-sys`.

## Layout dei file

Solo le implementazioni referenziate esternamente tramite percorso conservano `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); gli altri moduli sono privati e gli elementi pubblici vengono esportati in modo piatto dalla radice del crate.

- `src/lib.rs`: dichiarazioni dei moduli, attivazione tramite feature ed esportazioni pubbliche.
- `src/raw.rs`: trait `RawQueue` e `RawSelectQueue`.
- `src/pad.rs`: wrapper `CachePad` con allineamento alla linea di cache.
- `src/lap.rs`: aritmetica dei ticket e mapping degli slot per gli anelli limitati.
- `src/heap.rs`: riduzione della frequenza di compattazione dell'heap in glibc, evitando di attivare `malloc_trim` a ogni rilascio.
- `src/shm_util.rs`: utility per allineamento, calcolo del layout e verifica dei confini nell'area condivisa.
- `src/spsc_ring.rs`: anello SPSC limitato e variante con allocazione lazy.
- `src/mpsc_ring.rs`: anello MPSC limitato.
- `src/mpmc_ring.rs`: anello MPMC limitato.
- `src/turn_ring.rs`: anello per i numeri di ticket condiviso da `MpscRing` e `MpmcRing`; tipo interno, non esportato.
- `src/seg_spare.rs`: pool di blocchi di riserva `SparePool` e protocollo per blocchi `SpareBlock` delle code segmentate; tipi interni.
- `src/one.rs`: code SPSC, MPSC e MPMC con capacità 1.
- `src/seg_spsc.rs`: coda SPSC segmentata illimitata.
- `src/seg_mpsc.rs`: coda MPSC segmentata illimitata, con una singola catena di ticket e FIFO globale tra produttori.
- `src/seg_shard.rs`: meccanismo di corsie condiviso tra le code segmentate MPSC e MPMC: cache per corsia di thread, tabella di installazione pigra, contesa alla prima installazione, recupero dei blocchi di riserva, scansione tramite bitmap e distruzione (feature `std`).
- `src/seg_mpsc_shard.rs`: variante MPSC illimitata suddivisa per thread di produzione; ogni corsia è una `MpscSeg` indipendente, con ordine FIFO all'interno dello stesso thread e ordine non garantito tra thread (feature `std`).
- `src/seg_mpmc.rs`: coda MPMC segmentata illimitata, con una singola catena di ticket e FIFO globale tra produttori.
- `src/seg_mpmc_shard.rs`: variante MPMC illimitata suddivisa per thread di produzione; ogni corsia è una `MpmcSeg` indipendente e i consumatori scansionano tutte le corsie, con ordine FIFO all'interno dello stesso thread e ordine non garantito tra thread (feature `std`).
- `src/awake.rs`: flag di risveglio a tre stati.
- `src/sleep_gate.rs`: porta di sospensione `SleepGate`, con lo stato `PENDING` per i reclami in corso.
- `src/oneshot.rs`: handoff monouso di un singolo valore tramite `OneshotTx`, `OneshotRx` e `oneshot` (feature `std`).
- `src/backoff.rs`: backoff con spin e yield.
- `src/park.rs`: attesa su indirizzi intra-processo, risveglio e campanello (feature `std`).
- `src/barrier.rs`: barriere di memoria per i confini di risveglio, suddivise in quattro gruppi.
  - Coppie asimmetriche: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Quando Linux registra `membarrier` in modalità expedited, il percorso caldo non usa barriere hardware; Windows usa `compiler_fence` e, nel percorso freddo, `FlushProcessWriteBuffers`. `light_barrier_free` indica se la semibarriera leggera nativa è priva di barriere hardware, consentendo al chiamante di scegliere tra i due protocolli.
  - SC simmetriche: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Ausiliari di rilevamento post-RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Barriera di arresto: `park_fence`.
- `src/park_shared.rs`: driver `SharedPark` tra processi (feature `std`) e tabella di attesa condivisa utilizzabile senza `std`.
- `src/shm_ring.rs`: anelli SPSC e MPSC in memoria condivisa (feature `shm`).
- `src/shm_slab.rs`: slab paginato in memoria condivisa (feature `shm`).
- `src/spin_stat.rs`: contatori locali al thread per la defezione e per le letture in corso (funzionalità `spin-stats`).
- `src/error.rs`: `ShmError` (feature `shm`).

## Uso e interfacce

All'interno di un processo, i cicli, le code a slot singolo e quelle segmentate implementano tutti `hio_queue::RawQueue`. I metodi per l'inserimento e la rimozione sono `unsafe`: il chiamante deve garantire che per ogni coda siano presenti solo i produttori e i consumatori consentiti: uno per ciascuno in SPSC, più produttori e un solo consumatore in MPSC, e un numero arbitrario in MPMC. `len`, `cap`, `is_empty` e `is_full` sono cursori di sola lettura, condivisibili in modo sicuro. I marcatori `MultiProducer` e `MultiConsumer` indicano che la coda ammette più produttori o consumatori; i canali di livello superiore utilizzano queste informazioni per limitare la clonazione dei handle degli endpoint. `LazySpscRing` implementa solo `RawQueue`; gli altri cicli limitati, le code a slot singolo e quelle segmentate implementano anche `RawSelectQueue`, per consentire al selettore di effettuare un recupero in due fasi.

### Anelli limitati

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: In questo esempio, produttore e consumatore sono unici.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

La versione completa ed eseguibile è disponibile in `examples/queue_basic.rs` (dimostra sia il passaggio a slot singolo che le code segmentate).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` e `MpmcRing::new(cap)` creano code con capacità logica `cap`.

`SpscRing` e `LazySpscRing` forniscono `unsafe push_batch` e `unsafe pop_batch`; `MpscRing` fornisce `unsafe pop_batch` (il chiamante deve essere l'unico consumatore). In SPSC, `unsafe pop_batch_mapped` avanza comunque il cursore del consumatore se la closure di mappatura va in panic; gli slot già estratti non verranno letti nuovamente. La closure di mappatura non deve richiamare lo stesso ciclo. `LazySpscRing` non alloca l'array di slot prima della prima scrittura; `is_allocated` ne riporta lo stato.

`MpscRing` e `MpmcRing` condividono il ciclo interno di ticket `TurnRing`, che individua gli slot tramite il numero di ticket. Utilizzano i marker di slot `Release` per pubblicare gli elementi, abbinati a barriere asimmetriche (barriera leggera per i produttori, barriera pesante per i consumatori in attesa), in coordinamento con il rilevamento di code vuote da parte del selettore; il lato consumatore di `MpscRing` scrive solo nella propria cache e non esegue CAS.

### Handoff a slot singolo e code segmentate

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: In questo esempio, produttore e consumatore sono unici.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` e `OneMpmc::new()` non accettano una capacità; la capacità logica è fissa a 1 e stato e slot sono incorporati nella struttura.

`SpscSeg::new()`, `MpscSeg::new()` e `MpmcSeg::new()` creano code illimitate. `push` non restituisce errori, ma è `unsafe`: il chiamante deve essere l'unico produttore. `try_pop` richiede analogamente un consumatore unico. `trim_spare` rilascia i blocchi nel pool di riserva e ne restituisce il numero.

### Risveglio, backoff e parcheggio

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Mittente: restituisce true se la destinazione è già sveglia, senza chiamate di sistema; se un risveglio in corso non si è ancora concluso, esegue direttamente la chiamata di sistema
let already_awake = flag.mark_notified();
// Ciclo della destinazione: pubblica IDLE e restituisce se esiste un risveglio in competizione
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

La versione completa ed eseguibile è disponibile in `examples/wake_backoff.rs`.

`new` di `AwakeFlag` restituisce lo stato `AWAKE`; `set_awake` cancella le notifiche pendenti, mentre `reset_to_idle` pubblica `IDLE` prima di entrare in sospensione. `mark_notified` registra il risveglio e segnala se questa operazione richiede una chiamata di sistema: restituisce vero se la destinazione è sveglia. Se è presente soltanto il bit `NOTIFIED`, la chiamata di un altro mittente è ancora in corso; si attende quindi la sua conclusione con uno spin limitato e yield. Se la destinazione passa ad `AWAKE`, il risveglio è considerato consegnato; se il reclamo viene revocato, viene effettuato un nuovo reclamo e la funzione restituisce falso, lasciando al chiamante l’esecuzione della chiamata di sistema.

`BackoffCfg::new(spin_limit, yield_limit)` specifica il budget; `Backoff::new` utilizza la configurazione globale corrente, `with_cfg` una configurazione esplicita, `with_profile` accetta le profondità di spin e yield derivate da `HardwareProfile`, mentre `for_selector_wait` è destinato all’attesa bloccante dei selettori. `spin`, `snooze` e `yield_now` fanno avanzare la sequenza, `is_done` segnala l’esaurimento del budget e `reset` ricomincia da capo. `set_cfg` sovrascrive la configurazione a livello di processo e `active_cfg` restituisce quella effettivamente in uso.

`wait`, `wait_timeout`, `wake_one` e `wake_all` del modulo `hio_queue::park` operano su `AtomicU32`. `Doorbell` fornisce `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` e `park_until`.

### Interfaccia di coda di basso livello

`RawQueue` definisce `Item` e `IS_BOUNDED` e fornisce i metodi seguenti:

- `unsafe try_push_ptr`: sposta un elemento da un puntatore; in caso di successo, la proprietà viene trasferita alla coda.
- `unsafe try_push` e `unsafe try_push_one`: inseriscono il valore per copia e, in caso di fallimento, restituiscono il valore originale; il chiamante deve essere un produttore autorizzato per la coda. `try_push_one` effettua un solo tentativo: se il ciclo è pieno, fallisce immediatamente senza eseguire lo spinning di tolleranza del mittente in blocco, consentendo ai mittenti asincroni e a `try_send` di gestire autonomamente il budget di ritentativa.
- `unsafe try_pop` e `unsafe try_pop_final`: estraggono un elemento; il chiamante deve essere un consumatore autorizzato per la coda. Quest'ultima versione è destinata a verifiche successive nei percorsi di attesa e selezione.
- `len`, `cap`, `is_empty`, `is_full`: interrogano lunghezza e capacità; per le code illimitate, `cap` restituisce `None`.

`RawSelectQueue` aggiunge `Token` e `CLAIM_ON_SELECT` e fornisce:

- `unsafe try_select`: tenta di selezionare il prossimo elemento leggibile e restituisce un token; se `CLAIM_ON_SELECT` è true, occupa anche lo slot.
- `unsafe read_token`: estrae l’elemento in base al token.
- `unsafe drop_token`: scarta il token di uno slot riservato ma non letto; deve essere chiamato quando `CLAIM_ON_SELECT` è true.

`CLAIM_ON_SELECT` è true per `MpmcRing`, `OneMpmc`, `MpmcSeg` e `MpmcShardSeg`; per le altre implementazioni è false.

`CachePad<T>` allinea il valore a una riga di cache; si costruisce con `CachePad::new` e i suoi campi pubblici contengono direttamente il valore interno.

### Attesa tra processi

`OsSharedPark` implementa `wait_u32`, `wake_one` e `wake_all` di `hio_trait::SharedPark`. Su macOS risolve `os_sync_wait_on_address` tramite `dlsym`; su Linux utilizza `FUTEX_WAIT_BITSET` con un limite di tempo basato su un clock monotono; Miri usa una tabella intra-processo. Gli altri sistemi restituiscono `Unsupported`. La tabella intra-processo suddivide i dati in bucket tramite hash dell'indirizzo; `wake_one` risveglia l'intero bucket, e gli altri soggetti in attesa al suo interno riesaminano il proprio valore prima di tornare in attesa, evitando che i risvegli relativi a indirizzi in conflitto vadano persi.

`ShmParkTable<BUCKET>` è una tabella dei conteggi di attesa situata all'inizio della regione condivisa, contenente `magic`, `region_hash` e `wait_cnt_li`; `init_in_place(region_hash)` ne completa l'inizializzazione. In ogni parola di bucket, i 16 bit superiori contengono l'epoch corrente in rotazione, mentre i 16 bit inferiori contengono il numero di attese nell'epoch attuale. Su Windows, le attese inter-processo ruotano tra 16 semafori nominati in base a `epoch & 15`; indirizzi diversi all'interno dello stesso bucket non si sottraggono a vicenda i risvegli.

`ShmParkCtx::new(table, base_addr)` associa la tabella di attesa all'indirizzo di base della mappatura del processo corrente; `rel_offset` converte gli indirizzi atomici in offset all'interno della mappatura. Su Windows, questo contesto detiene gli handle dei semafori nominati aperti per le attese inter-processo e li chiude tutti con `CloseHandle` alla distruzione del contesto, eliminando la cache persistente a livello di processo.

### Anelli in memoria condivisa e strutture paginate

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

La versione completa ed eseguibile è disponibile in `examples/shm_ring.rs`.

L'indirizzo di base dell'area condivisa di `ShmSpscRing` e `ShmMpscRing` è allineato ad almeno 128 byte; `ShmRingHdr`, `ShmProducerLine` e `ShmConsumerLine` si trovano rispettivamente agli offset 0, 128 e 256. Il tipo degli elementi di entrambi i ring richiede `Copy`; `ShmPagedSlab` richiede `ShmPlain`, ovvero un tipo `Copy` senza padding, senza puntatori e valido per qualsiasi pattern di bit; scalari e array sono già implementati. `usize` e `isize` vengono utilizzati con la stessa larghezza di parola su entrambe le parti; in caso di condivisione tra architetture diverse è necessario passare a tipi a larghezza fissa.

Le strutture personalizzate annotate con `#[repr(C)]` possono essere implementate autonomamente a condizione che i campi non contengano padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: I campi sono disposti in modo compatto, senza padding, e tutti i pattern di bit degli interi sono validi.
unsafe impl ShmPlain for Row {}
```

Costruzione e collegamento:

- `required_byte_len(cap)` restituisce il numero esatto di byte.
- `init_in_slice` esegue l’inizializzazione all’interno di uno slice scrivibile.
- `unsafe init_raw` esegue l’inizializzazione su un puntatore grezzo al mapping.
- `unsafe attach_raw` e `unsafe attach_shm` si collegano a un mapping già inizializzato; `attach_shm` accetta `hio_trait::ShmRegion`.

`ShmSpscRing` fornisce `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` e `cap`. `ShmMpscRing` fornisce `try_push`, `try_pop`, `len`, `is_empty` e `cap`.

L’anello SPSC isola gli stati di produttore e consumatore ed è adatto all’uso di un anello per ogni PID di processo worker. L’anello MPSC presuppone che i produttori siano reciprocamente fidati: se un produttore si arresta in modo anomalo dopo aver reclamato `tail` e prima di aver pubblicato `slot.turn`, il consumatore si fermerà su quello slot incompleto.

`ShmPagedSlab<T: ShmPlain>` alloca slot all'interno di un'area pre-mappata di dimensioni fisse e fornisce `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` e `for_each_live`.

Se la closure di `update` va in panic, lo slot viene ripristinato allo stato `TAG_LIVE` precedente all'aggiornamento; il payload non viene modificato e il vecchio handle rimane valido. Gli slot già allocati ripristinano i bit della bitmap cancellati erroneamente da operazioni `free` in ritardo.

Se il lato scrittore crasha durante `alloc` o `update`, lo slot rimane permanentemente in stato di scrittura: `free`, `update` e `try_read_snapshot` falliranno sempre su di esso, e lo slot non verrà più allocato. I limiti di crash del lato ring sono descritti nella documentazione del modulo in `src/shm_ring.rs`; per il lato slab, si fa riferimento a questa nota.

Gli stati degli slot sono contrassegnati da `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` e `TAG_RETIRED`; una volta raggiunto `SHM_GEN_MAX`, lo slot viene ritirato in modo permanente. `ShmHandle` incapsula il numero di pagina, il numero di slot e la generazione, e fornisce `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` e `from_u64`.

`ShmError` include `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` e `SlabFull`. `ShmSlabHdr` è la struttura esportata per l'intestazione dello slab; la struttura degli slot non viene esportata.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
