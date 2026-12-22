[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Livello puramente contrattuale del runtime hio, che copre trasferimento di buffer, scatter/gather, batching dei datagrammi, topologia hardware, risveglio cross-core e interfacce di piattaforma, protocollo e driver file.

Le system call completive ancora in corso devono comunque trattenere il buffer, quindi `IoBuf` scompone il buffer in un token proprietario e nell'indirizzo e nella lunghezza richiesti dal kernel; al ritorno della chiamata il buffer viene ricostruito dal token.

Con token dello stesso layout si riscrive direttamente il buffer originale nell'heap, e scomposizione e ricostruzione non producono allocazioni extra; con layout del token diverso si passa a una tabella di token separata, e durante l'unwinding si ripristinano gli elementi già scomposti.

## Caratteristiche principali

- Nessuna dipendenza esterna: solo la libreria standard; errori e diagnostica sono scritti a mano, per essere inoltrati in modo trasparente dai livelli superiori.
- Zero allocazioni extra per un singolo buffer: la scomposizione di `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` e frame a lunghezza fissa personalizzati trasferisce solo l'ownership.
- Riscrittura in place dei contenitori: `Vec<B>` e `Box<[B]>` riscrivono direttamente il buffer originale nell'heap quando token ed elementi hanno lo stesso layout; solo con layout diverso allocano una tabella di token separata; se durante la scomposizione si verifica un panic con unwinding, i token già prodotti vengono ripristinati e gli elementi non vengono perduti.
- Nessun ramo specifico per piattaforma: non compare alcuna compilazione condizionale per piattaforma; probing, binding ai core e risveglio sono implementati dai backend di ciascun sistema.
- Esportazione a percorso singolo: tutti i tipi pubblici si importano direttamente dalla radice del crate, ad esempio `hio_trait::UdpBatch`.
- Asserzioni di layout in fase di compilazione: `assert_size!` e `assert_align!` servono a fissare dimensione in byte e allineamento delle strutture critiche.

## Uso e interfacce

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Demo completa in [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfacce

I trait di buffer, scatter/gather e batching sono tutti `unsafe`: gli implementatori devono garantire che gli indirizzi siano stabili per tutta la durata del prestito e che il token detenga completamente l'ownership dell'allocazione.

### Trasferimento dei buffer

`IoBuf` buffer in sola lettura.

- `as_init`: prefisso inizializzato.
- `buf_ptr` / `buf_len` / `is_empty`: indirizzo, lunghezza e verifica di vuoto del prefisso.
- `into_raw`: scompone in token proprietario, indirizzo e lunghezza.
- `from_raw`: ricostruisce il buffer dal token e accetta contemporaneamente i token generati dai due percorsi di scomposizione, lettura e scrittura.

`IoBufMut` buffer scrivibile, estende `IoBuf` e `SetLen`.

- `as_uninit`: vista non inizializzata dell'intera capacità.
- `buf_mut_ptr` / `buf_cap`: indirizzo scrivibile e capacità totale.
- `into_raw_mut`: scompone in token, indirizzo scrivibile e capacità totale.

`SetLen` regola la lunghezza inizializzata visibile.

- `set_len`: la nuova lunghezza non deve superare la capacità; i byte sottostanti devono essere già inizializzati; un buffer senza capacità residua mantiene visibile l'intera sezione.

`IoBuf` è implementato per `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` e `&'static str`; `IoBufMut` e `SetLen` solo per i primi tre.

### Scatter/Gather

`IoSliceRaw` e `IoSliceMutRaw` sono voci `#[repr(C)]` corrispondenti a `iovec`, ciascuna fornisce la costante di voce vuota `EMPTY`; il layout di `WSABUF` è diverso e richiede una conversione campo per campo.

`IoVecBuf` vettore di buffer in sola lettura.

- `vec_len` / `total_len`: numero di elementi e somma delle lunghezze inizializzate.
- `into_raw_vec`: scrive `min(vec_len, dst_li.len())` voci e restituisce il numero di voci scritte.
- `from_raw`: ricostruisce il contenitore dal token.

`IoVecBufMut` vettore di buffer scrivibile.

- `vec_len` / `total_cap`: numero di elementi e somma delle capacità.
- `into_raw_mut_vec`: scrive `min(vec_len, dst_li.len())` voci scrivibili.
- `from_raw`: ricostruisce il contenitore dal token.
- `set_vec_len`: assegna la lunghezza totale in ordine; gli elementi successivi vengono azzerati.

`[B; N]` pone i token sullo stack; `Vec<B>` e `Box<[B]>` riscrivono sul posto quando token ed elementi hanno lo stesso layout, mentre con layout diverso creano una tabella di token separata.

### Batching dei datagrammi

`UdpBatch`: batch di datagrammi inviato con una singola chiamata.

- `batch_len` / `batch_cap`: numero corrente di datagrammi e numero massimo di slot.
- `into_raw_batch`: scrive contemporaneamente le voci di payload e gli indirizzi di destinazione; il numero scritto è il minimo tra `batch_len`, la tabella dei payload e la tabella degli indirizzi.
- `from_raw_batch`: ricostruisce il batch dal token.

`UdpBatchMut`: batch di datagrammi ricevuto con una singola chiamata.

- `batch_len` / `batch_cap`: numero di slot e numero massimo di slot.
- `into_raw_mut_batch`: scrive le voci di payload scrivibili.
- `from_raw_mut_batch`: ricostruisce il batch dal token.
- `set_batch_len`: applica i metadati in ordine, azzera gli slot finali non riportati e non modifica `batch_len`.

`UdpPktMeta`: metadati di completamento di un singolo datagramma.

- `addr`: indirizzo sorgente in ricezione o indirizzo di destinazione in invio.
- `len`: lunghezza del payload.
- `gso_seg`: dimensione in byte del segmento riportata dall'offload lato ricezione, non il numero di segmenti.
- `ecn`: bit di Explicit Congestion Notification (ECN) del datagramma.

### Topologia hardware e binding ai core

`Topology` descrive i core logici disponibili al processo e seleziona i target di binding ai core in base alla strategia di placement.

- `probe`: rileva la topologia locale.
- `allowed_cpu_li`: sottoinsieme di core su cui il processo può essere eseguito, che riflette i vincoli `cpuset` del container e di `taskset`.
- `select_core_li`: seleziona al massimo `cnt` core in base a `Placement`; restituisce una lista vuota se `cnt` è 0 o l'insieme disponibile è vuoto.
- `pin_current` / `pin_verify`: associa il thread corrente al core specificato e rilegge per verifica.

`Placement` è per default `PerfCoreFirst`: prende prima tutti i thread principali dei core performance, poi i thread principali dei core efficiency, infine completa i sibling hyper-thread dei due tipi di core; `Auto` riempie prima i core fisici e poi usa i core sibling, senza distinguere core grandi e piccoli; `PinList` mantiene l'ordine del chiamante, scarta gli ID al di fuori dell'insieme disponibile e per gli ID duplicati mantiene solo la prima occorrenza.

`CpuInfo` registra `id`, `kind` (`Perf` / `Eff`), `numa` e `smt_group`; i thread dello stesso core fisico condividono `smt_group`. `CoreId` e `NumaId` sono i tipi di identificatore corrispondenti.

### Risveglio cross-core e ticket di drop

Ogni core possiede in esclusiva il proprio stato dei task `!Send`; core diversi e thread esterni non possono deallocarlo. `DropTicket` rinvia al core di creazione solo il puntatore e la sua funzione di rilascio, che vengono eseguiti dal thread di quel core.

- `RemoteWake`: `wake` interrompe l'event loop del core di destinazione; `wake_from_core` per default inoltra a `wake`, il backend può specializzarlo per usare il percorso di invio diretto.
- `DropReturn::send_ticket`: il produttore rimanda il ticket al core di destinazione; in caso di fallimento il ticket viene recuperato e può essere ritentato o lasciato per il rilascio quando il core proprietario sarà raggiungibile.
- `WakeSink`: coda di ticket lato core di destinazione; `drop_return` ottiene l'handle del produttore, `drain_ticket_li` esegue un ticket alla volta e restituisce il numero, `has_pending` serve al loop principale per decidere se occorre drenare; la closure deve eseguire o trattenere il ticket, scartarlo significa perdere l'allocazione che protegge.
- `DropTicket`: `new` non sicuro che incapsula un puntatore e una funzione di rilascio; `exec_on_owner` lo esegue sul core proprietario; non è né `Copy` né `Drop`, lo stesso ticket non può essere eseguito due volte, e scartarlo è una perdita esplicita anziché un rilascio silenzioso sul thread sbagliato.

### Piattaforma e rete pubblica

`Platform` seleziona una volta il backend e associa `Topo`, `Wake` e `Driver`.

- `probe_topo`: rileva la topologia hardware.
- `new_driver`: crea il driver dell'event loop e l'handle di risveglio in base a `DriverCfg`; il driver viene restituito in `Rc` e resta nel thread che lo ha creato.

`IoDriver` è pilotato da un thread su un singolo core.

- `flush_submit`: invia le operazioni in coda e restituisce il numero consegnato al kernel; quante inviarne per turno è deciso da `submit_all`.
- `submit_wait`: invia prima e poi attende il completamento; con `None` attende fino a completamento, risveglio o segnale, con `Some` limita la durata dell'attesa.
- `reclaim_idle`: hook di recupero in idle, circa una volta al secondo, con implementazione vuota per default.
- `local_wake`: ottiene l'handle di risveglio di quel loop.

`DriverCfg` descrive la capacità del ring ed è comune a tutti i backend.

- Per default `sq_cap` è 256, `cq_mult` è 2, `fixed_fd_cap` è 0 e `submit_all` è `true`.
- `cq_mult` è il multiplo della coda di completamento rispetto alla coda di sottomissione; maggiore di 1 consente di assorbire i completamenti che arrivano quando il loop è occupato.
- Quando `fixed_fd_cap` è 0, la registrazione fissa dei descrittori è disabilitata e il backend torna a inviare i descrittori per ogni operazione.
- Se `submit_all` è vero, a ogni turno vengono inviate tutte le operazioni in coda; altrimenti vengono inviate a lotti.

`NetDriver` si basa su `IoDriver` e definisce solo handle e pool di buffer.

- Tipi associati: `UnboundSock` spostabile tra thread, `Sock` e `BufPool` posseduti dal driver, `ManagedBuf` estratto dal pool.
- `sock_open` / `sock_adopt`: il primo apre e configura un handle non registrato nel thread del driver; l'`UnboundSock` restituito può essere spostato tra thread; il secondo lo adotta nel thread del core di destinazione, e ogni handle viene adottato una sola volta.
- `sock_from_std_tcp` / `sock_from_std_udp`: adotta un handle della libreria standard già connesso o già associato, senza riaprire il descrittore.
- `buf_pool_new`: crea un pool di `buf_cap` buffer da `buf_len` byte.
- `sock_close`: chiude l'handle e completa dopo che il kernel ha rilasciato il descrittore.
- `sock_drop`: contratto di distruzione sincrona; di default lo handle viene scartato direttamente. La distruzione a livello superiore lo utilizza per un rilascio a zero allocazioni nel thread chiamante, senza mettere in coda task né richiedere che l'event loop sia in esecuzione; il backend può sovrascrivere per restituire immediatamente il registro o lo slot di readiness.

`Domain` è `V4` / `V6`; `from_addr` ricava la famiglia dall'indirizzo. `SockType` è `Stream` / `Dgram`. `SockCfg` descrive le opzioni all'apertura: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` e `v6_only`; per default sono tutte disattivate o `None`, a discrezione del sistema.

### Protocolli ortogonali e driver file

`TcpDriver` fornisce operazioni su stream di byte sopra `NetDriver`.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: restituisce un handle non registrato e l'indirizzo del peer; l'handle verrà poi adottato da `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: il secondo può trasportare il primo segmento di payload nell'handshake; i backend che non possono farlo lo inviano dopo il completamento della connessione.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: l'ultimo recupera direttamente `ManagedBuf` dal pool e non restituisce più il numero di byte.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: lo zero-copy ripiega sull'invio normale quando non è disponibile, restituisce il numero di byte consegnati al kernel e non garantisce l'assenza di copia.
- `tcp_shutdown`: esegue una chiusura parziale o totale in base a `Shutdown`.

`AsDriverSock<D>` espone driver e handle dal wrapper del socket: `driver` restituisce `&Rc<D>`, `driver_sock` restituisce `&D::Sock`.

`KtlsKey` conserva il materiale di chiave per l'offload TLS del kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` e `seq`; `key_slice` / `iv_slice` restituiscono solo i byte validi; `Debug` nasconde la chiave; il distruttore la azzera con scritture volatile. `KtlsVersion` è `Tls12` / `Tls13`, `KtlsCipher` è `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` offre l'offload opzionale: per default `ktls_raw_fd` restituisce `None`, `install_ktls` restituisce non supportato, e `&T` e `&mut T` inoltrano automaticamente.

`UdpDriver` offre sia il percorso asincrono sia quello non bloccante.

- `udp_bind` / `udp_connect` / `udp_local_addr`; dopo la connessione sono disponibili chiamate a datagramma connesso più economiche.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: il backend può accettarli e poi ignorarli; `gso_max_seg` è il numero di byte di payload per segmento, 1 indica non disponibile.
- `udp_recv_from` / `udp_send_to`: singolo datagramma.
- `udp_recv_batch` / `udp_send_batch`: restituiscono il numero di datagrammi, non di byte.
- `udp_send_gso`: suddivide in segmenti contigui secondo `seg_size` e restituisce il totale dei byte di payload, non il numero di segmenti.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: tentano una sola volta; restituiscono `None` solo per `WouldBlock` o `EAGAIN`.

`UdsDriver` unifica gli stream locali tramite path.

- `uds_bind`: crea e associa un handle di ascolto, posseduto direttamente dal driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：invio e ricezione atomici della lista di handle nativi insieme al messaggio.

`WatchDriver` e `MountWatchDriver` integrano il monitoraggio di sistema e le modifiche di montaggio dei volumi in un unico loop di eventi.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` e `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` e `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` e `TtyDriver` forniscono i contratti di generazione di processi e modalità terminale multi-piattaforma, in cui `ProcSignal` comprende `Interrupt`, `Terminate`, `Kill`, `Suspend` e `Resume`.

`FsDriver` fornisce operazioni su file e directory sopra `IoDriver`.

- `direct_supported`: default `false`; solo quando è vero il chiamante tenta `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consuma l'handle; usarlo dopo la chiusura è un errore di compilazione.
- `file_drop`: contratto di distruzione sincrona; di default lo handle viene scartato direttamente. Durante la distruzione di `File`, lo utilizza per un rilascio a zero allocazioni nel thread chiamante, formando una doppia corsia con `file_close`; il backend può sovrascrivere per restituire in modo sincrono il descrittore e lo stato del lock.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` descrive le opzioni di apertura: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` e `mode`; per default non richiede alcun permesso, e `mode` è `0o666` per default. Se il backend non può soddisfare `direct`, l'apertura fallisce e non si ha buffering silenzioso; `no_cache` può essere ignorato.

`SyncMode` è `Data`, `Barrier` o `Full`; quest'ultimo è il più forte; se il dispositivo è più debole, esegue il flush più forte disponibile e riporta successo. `Advise` è `DontNeed`, `Sequential` o `Random`.

`FileStat` contiene `size`, `is_file`, `is_dir` e `mtime_ns`; il tempo di modifica è in nanosecondi con segno e può essere precedente all'epoca. `DirEntry` contiene `name`, `is_file` e `is_dir`; `name_str` restituisce `None` se il nome non è UTF-8.

`AsDriverFile<D>` espone `driver` e `driver_file`. `SendFileDriver` richiede sia `TcpDriver` sia `FsDriver`; `send_file_raw` invia un intervallo di file all'handle dello stream e restituisce il numero di byte trasferiti.

### Trait degli stream e hook di scheduling

I trait degli stream prendono in prestito soltanto l'ownership; i future restituiti non hanno alcun vincolo `Send`; `use<..>` cattura esattamente il prestito, quindi i tipi wrapper possono mantenere `&mut` attraverso un `.await`.

`AsyncReadRent` legge in sequenza in un buffer proprio.

- `read`: in caso di successo `Ok(n)` è compreso in `0..=buf_cap()` e il buffer ha questi `n` byte come prefisso inizializzato; `Ok(0)` indica fine dell'input o capacità non fornita.
- `read_vec`: scrive in ordine attraverso gli elementi, equivale a eseguire una `read` sul buffer concatenato.
- `&mut T` inoltra automaticamente.

`AsyncWriteRent` scrive in sequenza da un buffer proprio.

- `write`: una chiamata effettua al massimo una sottomissione; un conteggio parziale è normale; `Ok(0)` indica un buffer vuoto o che il destinatario non accetta più.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` inoltra automaticamente.

`AsyncReadAtRent` legge a un offset con `&self`, senza avanzare il cursore del file; `&T` e `&mut T` inoltrano entrambi.

`AsyncWriteAtRent` scrive a un offset con `&mut self`, in modo esclusivo per evitare interleaving; `&mut T` inoltra.

`AsyncReadManaged` presta una finestra di sola lettura, evitando copie byte per byte.

- `fill_buf`: restituisce una finestra immediatamente leggibile; una finestra vuota indica fine dell'input; durante il prestito lo stream non può più essere avanzato.
- `consume`: ritira `amt` byte dalla testa dell'ultima finestra; non deve superare la lunghezza di quella finestra; l'implementazione può troncare o andare in panic.
- `&mut T` inoltra automaticamente.

`LocalSpawn` accoda un task boxed sul core di appartenenza; il task non è `Send` e può catturare stato single-thread come `Rc` e `RefCell`; `&T` e `Rc<T>` inoltrano.

`Clock` legge nanosecondi monotoni dal core di appartenenza, con origine arbitraria, e i valori sono confrontabili solo con letture dello stesso clock; `&T` e `Rc<T>` inoltrano.

`ReclaimHook` si iscrive al recupero idle a bassa frequenza del loop; `on_reclaim` riceve `now_ns` e l'hook decide quanto stato rilasciare; il metodo prende `&self` e può essere registrato direttamente come `Rc<dyn ReclaimHook>`; `&T` e `Rc<T>` inoltrano.

### Errori e risultati

`BufResult<T, B>` è `(io::Result<T>, B)`: anche in caso di fallimento restituisce insieme il buffer, e si può destrutturare direttamente con `let (res, buf)`.

`TraitError` comprende `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` e `InvalidArg`, ed è convertibile in `io::Error`: `Io` viene propagato così com'è, mentre le altre varianti mappano rispettivamente su `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` e `InvalidInput`.

`assert_size!` fissa la dimensione in byte in fase di compilazione: `assert_size!(T, 64)` richiede esattamente 64, `assert_size!(T <= 24)` vieta solo di superare 24.

`assert_align!` fissa l'allineamento in fase di compilazione: `assert_align!(T, 64)` richiede che l'allineamento sia esattamente 64 byte.
