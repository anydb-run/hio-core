# hio_slab

hio è lo strato di base a basso consumo di memoria del runtime, che fornisce al ciclo di eventi single-core una catena di attesa invasiva, slot in transito gestiti tramite paging, chiavi di prontezza condivise tra backend edge e una tabella degli slot di sottoscrizione ai segnali.

Le chiamate di sistema completive trattengono il buffer e le strutture della piattaforma fino al ritorno, ma la task può essere annullata prima; lo scheduler deve inoltre svuotare i risvegliatori in ordine FIFO e lasciare lato utente gli eventi edge che il kernel segnala una sola volta. Tutte queste strutture appartengono a un unico core e non sono condivise tra thread.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Lista di attesa intrusiva: `LinkNode` occupa 16 byte, individuata da puntatori ante/posteri e da un offset fisso; la lista non possiede gli elementi, `DrainGuard` implementa uno svuotamento FIFO sicuro alla ri-entrata tramite un sentinella, e le callback possono continuare a entrare in coda dopo il sentinella.
- Slot in volo: `InFlightSlot` è esattamente 64 byte, `SlotCtx` si trova all'offset 0 e le strutture di override di piattaforma possono passare l'indirizzo dello slot direttamente al kernel.
- Carico orfano: al momento dell'annullamento, i carichi con dimensione ≤ 24 byte e allineamento ≤ 8 byte sono memorizzati inline, gli altri sono boxati; in entrambi i casi la liberazione avviene solo al ricevimento del completamento, la distruzione resta sul core proprietario.
- Pagine: ogni pagina è di 4 KB e ospita 64 slot; `hio_trait::BitDir` inlinea la prima parola del bitmap e usa una volta `trailing_zeros` per individuare pagina e slot vuoti.
- Recupero adattivo: `PagedSlab::reclaim_idle` stima il numero di slot attivi tramite `hio_trait::EwmaWatermark` e rilascia
- Prevenzione ABA: durante il riciclo delle pagine, `gen_floor` viene avanzato secondo la regola di avvolgimento; le nuove pagine partono dal codice generazionale aggiornato, quindi i completamenti tardivi non andranno a colpire slot riutilizzati.
- Tabella slot densa a generazioni: `GenSlab<T>` memorizza i valori densamente tramite `entry_li`; gli indici liberi sono concatenati come lista collegata nello slot vuoto stesso, così con un payload `u64` ogni slot occupa solo 16 byte; la risoluzione per chiave è O(1). `iter` / `iter_mut` iterano con chiave; al raggiungimento del limite il codice generazionale avvolge a 1, gli slot restano sempre riutilizzabili; `reset` / `drain` mantengono per ogni indice una generazione successiva indipendente e le chiavi vecchie diventano invalide alla ricostruzione.
- Tabella slot piatta: `Slab<T>` utilizza indici `u32` per l'indirizzamento; i valori sono memorizzati in modo contiguo, gli indici liberi sono concatenati nello slot vuoto stesso e l'inserimento riutilizza il buco più recente; i gestori non portano un codice generazionale e sono affidati a proprietari già protetti da conteggio riferimenti: in regime stazionario non si allocano.
- Tabella hook deboli: `WeakHookList<T>` promuove gli hook deboli in un buffer di gestori forti riutilizzabile; nelle round stazionarie non si allocano. `take_live` / `give_back` consentono alle callback di eseguirsi fuori dal prestito; `has_reclaim` permette al ciclo idle di decidere se è ancora necessario un risveglio.
- Guardie di ripristino buffer: `RawGuard` e le guardie tipizzate risiedono in `hio_trait`; al drop o al ripristino esplicito ricostuiscono il token. La tabella slot in sé non dipende dall'implementazione del contratto di buffering.
- Coda di lavoro differita: `DeferQueue<O, T>` usa un `RefCell` per conservare gli elementi pendenti sul core corrente; se un gestore viene distrutto durante il prestito del ciclo, il rilascio viene posticipato alla round successiva. Lo svuotamento estrae prima l'intera coda; le callback possono reinserire in coda in modo re-entrante.
- Chiave di prontezza: `ReadyKey` comprime l'indice dello slot e il codice generazionale in un word a 64 bit; `encode` / `decode` formano l'ABI condivisa da epoll `udata`, kqueue `udata` e chiavi di completamento. `GEN_MAX` e `READY_PER_SEG` fissano rispettivamente il tetto del codice generazionale e il numero di slot per segmento.
- Tabella slot segnali: `SignalTable` riusa gli
- Base portabile: compilata con `#![no_std]` + `alloc`, non introduce alcun tipo di lock, atomico o condiviso tra core, ad eccezione di `hio_trait`; solo Unix e Windows utilizzano l'allocazione di piattaforma e l'allocazione di memoria virtuale; per i target senza sistema operativo si ricorre all'allocatore globale.
- Tabella di slot per oggetti generazionali a pagine: `PagedGenSlab<T>` memorizza valori `T` arbitrari in `[MaybeUninit<T>; 64]`, in un bitmap di occupazione a 64 bit `occ` e in un bitmap gerarchico `hole` (`BitDir`), eliminando l'overhead del discriminatore di `Option<T>`; `reclaim_idle` condivide con `PagedSlab` la soglia EWMA e, dopo carichi a picco, mantiene le pagine invece di attivarle e disattivarle ripetutamente.
- Layout a tempo di compilazione: le strutture chiave hanno dimensione e allineamento in byte fissati da `assert_size!` e `assert_align!`.

## Controllo delle funzionalità

- `std` (predefinito): si limita a inoltrare `hio_trait/std`, senza modificare il comportamento di build dell'host.
- Disattivata la funzionalità predefinita, il crate viene compilato con `#![no_std]` + `alloc` e può essere riutilizzato su `target_os = "none"`; l'allocazione di memoria virtuale di piattaforma viene ridotta all'allocatore globale.

## Layout dei file

- `src/lib.rs`: esportazione dei moduli, tutti i tipi pubblici sono importati dalla radice della crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` da 64 byte, chiavi generazionali e contesto del carico orfano.
- `src/paged.rs`: pagine da 4 KB, bit-mappi a due livelli e raccolta a livello di pagina.
- `src/paged_gen.rs`: tabella di slot generazionali a pagine a 64 slot `PagedGenSlab<T>` e `SlabKey` composte da `[MaybeUninit<T>; 64]`.
- `src/gen_slab.rs`: tabella di slot densa generazionale `GenSlab<T>`.
- `src/slab.rs`: tabella di slot piatta `Slab<T>` indicizzata tramite `u32`.
- `src/defer.rs`: coda di lavoro differita per il core corrente `DeferQueue` e logica per determinare il proprietario `DeferOwner`.
- `src/weak_hook.rs`: tabella di hook deboli `WeakHookList` e soglia di capacità libera `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` e `READY_PER_SEG`.
- `src/signal.rs`: tabella di slot per l'abbonamento ai segnali `SignalTable` e risultato del polling `SignalPoll`.
- `src/waker.rs`: slot per risvegliatori a slot singolo `WakerSlot`, che utilizza un `Cell<Option<Waker>>` interamente sicuro per consentire ai nodi in attesa sullo stack di sostituire e recuperare il risvegliatore al di fuori del borrow.
- `src/weak_hook.rs`: registro di hook deboli `WeakHookList<T>`, che supporta la rimozione selettiva, lo svuotamento e il recupero della capacità libera.
- `examples/slab_basic.rs`: dimostrazione completa ed eseguibile.

## Uso e interfacce

```rust
//! Esercitazione sui componenti di base di `hio_slab`: catene di attesa intrusive e slot in transizione a pagine.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Limite massimo per i figli inline il cui payload supera 24 byte, resi `!Send` tramite `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// Attesore incorporato a un offset fisso con nodi collegati.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: per l'intera durata del ciclo di vita di `Waiter`, `node` mantiene tale offset di byte,
// e ogni attesore già collegato è contenuto in un `Box` fisso e non viene mai spostato.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Catena intrusiva: gli attesori fissi entrano in coda dalla coda della lista, mentre i guardiani la svuotano in ordine FIFO,
  // e durante la distruzione il sentinella viene rimosso dalla catena.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: gli attesori impacchettati rimangono fissi per tutta la durata dello svuotamento,
    // e vengono collegati a questa catena una sola volta.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: la sentinella rimane fissa per tutta la durata di vita del guardiano, inizialmente non è collegata,
  // e durante la distruzione del guardiano la lista non viene presa in prestito.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: l'attesore rimosso rimane in possesso di `waiter_li`, il cui ciclo di vita è più lungo del ciclo,
    // e ne mantiene la posizione fissa.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Slot in transizione: lo slot indipendente illustra `arm`; la tabella di slot a pagine rilascia chiavi protette da generazione,
  // e recupera le pagine completamente libere.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // Un future scartato consegna un payload più grande del buffer inline. Lo slot lo incapsula,
  // e lo rilascia solo quando arriva il completamento del kernel.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

Demo completa in [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interfacce

### Lista intrusiva

`LinkTarget` dichiara l'offset in byte `NODE_OFFSET` dell'`LinkNode` incorporato; una volta entrato nella lista, il valore deve mantenere un indirizzo fisso: nella demo si usa `Box` con pinning.

`IntrusiveList<T>` non possiede gli elementi, riscrive solo i puntatori dei nodi.

- `new` / `is_empty`: crea una lista vuota e verifica se è vuota.
- `push_back` / `push_front`: inserisce in coda o in testa; il chiamante garantisce che il target sia fisso e non collegato a un'altra lista.
- `peek_front`: legge il target in testa alla catena senza rimuoverlo.
- `pop_front` / `pop_back`: rimuove dalla lista e restituisce il target.
- `remove`: rimuove il target specificato in tempo costante; restituisce `false` se non è nella lista.
- `detach_all`: prende l'intera lista in tempo costante, lasciando l'originale vuota.

`DrainGuard::new` appende il sentinella in coda; `pop_next` restituisce in sequenza gli elementi precedenti al sentinella; alla distruzione della guardia il sentinella viene rimosso. Durante lo svuotamento le callback possono solo `push_back` o `remove`; i nuovi elementi finiscono dopo il sentinella e non estendono il turno corrente.

### Slot in volo

`SlotState` è `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` è fisso a 64 byte; stato e marker orfano sono compressi nello stesso byte.

- `new`: crea uno slot libero con il codice generazionale specificato.
- `arm`: lo slot passa da libero a `Submitted`, registrando il tipo di operazione e il marker ausiliario.
- `register_waker` / `complete` / `complete_notif`: registrazione del waker, applicazione del completamento; le operazioni a due fasi entrano prima in `PendingNotif`, il waker viene chiamato al completamento della seconda fase.
- `take_result`: dopo il completamento, estrae il codice risultato e la flag di completamento.
- `abandon`: cede il payload quando il task viene scartato; i payload di dimensione non superiore a 24 byte e allineamento non superiore a 8 byte sono memorizzati inline, gli altri incapsulati, e vengono distrutti solo all'arrivo del completamento. Restituisce `(rilasciabile subito, waker parcheggiato)`, il waker viene restituito al chiamante per essere distrutto fuori dal prestito.
- `abandon_keep_ctx`: quando il kernel detiene ancora la struttura di sovrapposizione del contesto cambia solo lo stato, senza scrivere il payload; restituisce anch'esso `(rilasciabile subito, waker parcheggiato)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leggono stato, marker e codice generazionale.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ottiene l'indirizzo grezzo del contesto; `gen_raw` legge la generazione senza formare un riferimento.

`SlotCtx` è una union di 32 byte, con offset 0 coincidente con l'indirizzo dello slot. Scrittura del payload, distruzione e vista di sovrapposizione della piattaforma sono tutte gestite internamente da `InFlightSlot`.

- `is_inline`: determina se il payload può essere memorizzato inline.

`SlotKey` è composto da `idx` e `r#gen`; `encode` / `decode` convertono tra una parola a 64 bit e una chiave. `CompleteAction` è `None`, `Wake` e `ReleaseSlot`.

### Pannello a pagine

`PagedSlab` gestisce 64 slot in volo a pagine da 4 KB; `SLOT_PER_PAGE` è il numero di slot per pagina, `Page` è il tipo di layout della pagina, asserito a tempo di compilazione come 4096 byte con allineamento 4096.

- `new` / `with_min_keep_page`: crea la tabella e imposta il numero minimo di pagine da conservare.
- `alloc` / `free` / `free_take_waker`: alloca uno slot caricato e restituisce la chiave, oppure rilascia tramite chiave; il percorso di annullamento usa `free_take_waker` per recuperare il waker parcheggiato e distruggerlo fuori dal prestito. Dopo il rilascio la generazione avanza per wraparound e lo slot torna sempre nella bitmap dei liberi.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ottengono per chiave rispettivamente un puntatore raw, una vista condivisa o una vista esclusiva; una chiave scaduta restituisce `None`.
- `reclaim_idle`: riceve un orologio in nanosecondi monotono, rilascia le pagine vuote secondo l'obiettivo EWMA e restituisce il numero di pagine.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: numero di slot attivi, numero di pagine attive e punto di partenza della generazione per le nuove pagine.

### Tabella di slot generazionali a oggetti paginata

`PagedGenSlab<T>` gestisce oggetti arbitrari `T` con `[MaybeUninit<T>; 64]` insieme alla bitmap `occ`, alla guardia di distruzione `Page::drop` e alla bitmap gerarchica `hole` (`BitDir`), e rilascia automaticamente le pagine completamente vuote con la bonifica a livello di pagina.

- `new`: crea una tabella vuota.
- `insert` / `try_insert_with`: alloca uno slot e genera la chiave con protezione generazionale `SlabKey`; quest'ultima consente di associare risorse esterne a una chiave predefinita durante la costruzione e di eseguire un rollback senza perdite in caso di fallimento.
- `remove` / `get` / `get_mut`: dopo aver verificato la generazione tramite chiave, estrae o prende in prestito il valore; le chiavi di generazioni precedenti restituiscono `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: in base al livello EWMA rilascia le pagine completamente vuote in eccesso rispetto alla domanda smussata, avanza `gen_floor` secondo la regola del wraparound per prevenire ABA; la seconda notifica inoltre al chiamante gli indici delle pagine restituite.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: itera sui valori vivi, interroga la dimensione e il numero di pagine sottostanti.

### Tabella di slot densa generazionale

`GenSlab<T>` memorizza i valori in modo denso per indice, gli indici liberi sono concatenati nello slot vuoto stesso, e la ricerca effettua solo un controllo del limite superiore della generazione e un confronto di stato.

- `new` / `with_gen` / `with_gen_max`: crea la tabella, con possibilità di impostare il limite inferiore di generazione o il limite superiore di wraparound per i nuovi slot; se il limite inferiore o superiore non è in `1..=GEN_MAX`, o se il limite inferiore è maggiore del superiore, si verifica un panic nel punto di chiamata, mentre le chiamate costanti generano un errore in fase di compilazione.
- `insert` / `remove`: inserisce un valore e lo restituisce con la chiave, oppure recupera il valore tramite chiave; se la generazione della chiave non corrisponde, `remove` restituisce `None`.
- `get` / `get_mut` / `contains`: risolve un valore vivo tramite chiave; le chiavi scadute e gli indici fuori dalla tabella restituiscono `None`.
- `iter` / `iter_mut`: itera sui valori vivi con le rispettive chiavi.
- `len` / `is_empty` / `slot_cnt`: numero di valori vivi, controllo di vuoto e numero di slot allocati.
- `reset` / `drain`: svuota e rilascia l'array di slot, registrando per ogni indice una generazione successiva indipendente (usata per indice; la coda non ricostruita viene conservata fino alla ricostruzione di quell'indice); le chiavi ancora valide prima del reset diventano invalide alla prima ricostruzione dell'indice corrispondente.

Dopo `GEN_MAX` la generazione riavvolge a 1, lo slot è sempre riutilizzabile e non si verificano perdite per esaurimento delle generazioni.

### Tabella di slot piatta

`Slab<T>` memorizza i valori in modo denso per indice `u32`, gli indici liberi sono concatenati nello slot vuoto stesso; l'handle non porta generazione, e la sicurezza del riutilizzo è garantita dal conteggio dei riferimenti del proprietario stesso.

- `new`: crea una tabella vuota.
- `insert` / `remove`: associa un valore e restituisce l'indice, oppure recupera il valore tramite indice; un indice non valido restituisce `None`.
- `get` / `get_mut`: risolve un valore vivo tramite indice.
- `clear`: rilascia tutti i valori e restituisce gli slot alla tabella dei liberi.
- `len` / `is_empty` / `slot_cnt`: numero di valori vivi, controllo di vuoto e numero di slot allocati.

### Coda di lavoro differito

`DeferOwner` determina il proprietario a cui appartiene un elemento della coda: `Weak<T>` diventa invalido quando il conteggio forte scende a zero, `Rc<T>` è sempre vivo, `()` indica nessuna distinzione di proprietario; `is_alive` / `same_owner` sono usati per la potatura e lo svuotamento.

`DeferQueue<O, T>` memorizza `(proprietario, elemento)`, rispecchia lo stato non vuoto con `Cell<bool>`, e il controllo di vuoto non prende in prestito la coda.

- `new`: crea una coda vuota senza allocazione.
- `push`: accoda un elemento per il proprietario specificato.
- `is_empty` / `len`: se la coda è vuota e il numero effettivo di elementi.
- `retain_other`: scarta gli elementi del proprietario specificato, conservando quelli degli altri cicli sullo stesso thread, da usare alla chiusura del ciclo.
- `drain_with`: estrae l'intera coda ed esegue il callback elemento per elemento per i proprietari vivi; all'interno del callback è possibile chiamare di nuovo `push`, e i nuovi elementi restano per il ciclo successivo.
- `take_all`: preleva tutti gli elementi (inclusi quelli con proprietario non più valido).

### Tabella di hook deboli

`WeakHookList<T: ?Sized>` registra hook tramite `Weak`, supporta `Weak<dyn Trait>` e non prolunga la vita del proprietario; il buffer degli handle forti viene riutilizzato tra i cicli e viene rilasciato solo quando la lista è vuota e la capacità supera `IDLE_CAP` (8).

- `new`: crea una tabella vuota senza allocazione.
- `register` / `register_rc`: registra rispettivamente da `Weak<T>` o `&Rc<T>`.
- `is_empty` / `len`: numero di registrazioni, incluse quelle non più valide.
- `take_live` / `give_back`: sposta gli hook attivi nel buffer temporaneo e li restituisce al termine del prestito; il callback può rientrare in sicurezza nel ciclo tra questi due passaggi.
- `drain_with`: completa internamente lo spostamento, l'esecuzione e la restituzione; durante il callback non è consentita la rientrata.
- `has_reclaim` (richiede `T: ReclaimHook`): indica se almeno uno hook attivo detiene ancora memoria recuperabile, affinché il ciclo di idle possa decidere se continuare a programmare il recupero.
- `has_idle_capacity` / `reclaim_idle`: segnala e rilascia lo spazio in eccesso del buffer secondo `IDLE_CAP`; `has_idle_capacity_with` e `reclaim_idle_with` accettano una soglia personalizzata.
- `clear`: scarta tutti gli hook e i buffer.

### Chiavi pronte

`ReadyKey` è composto da `idx` e `r#gen`; `encode` / `decode` effettuano la conversione tra una parola a 64 bit e la chiave, e costituiscono l'ABI condivisa con `udata` di epoll, `udata` di kqueue e le chiavi di completamento.

- `new`: impacchetta l'indice dello slot e il codice di generazione.
- `encode` / `decode`: effettuano la conversione tra `u64` e la chiave, posizionando il codice di generazione nei 32 bit superiori.
- `GEN_MAX`: limite massimo del codice di generazione (2³¹ − 1); una volta raggiunto, il valore torna a 1 e le consegne proseguono senza ritirare lo slot.
- `READY_PER_SEG`: 64 slot pronti per segmento, da utilizzare quando il backend gestisce autonomamente l'allocazione degli array di slot.

`SignalTable` conserva gli slot di sottoscrizione ai segnali; `open` / `release` / `poll_next` / `clear_waker` utilizzano tutti un `ReadyKey` a 8 byte; `release` esegue in un'unica ricerca la verifica di completamento e il rilascio, mentre `poll_next` consegna prima i segnali in cache, poi gli errori, infine registra il risvegliatore e restituisce `Pending`.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
