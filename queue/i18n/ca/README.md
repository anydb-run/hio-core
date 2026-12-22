# hio_queue

Cues sense bloqueig i components de memòria compartida entre processos per a l'entorn d'execució de hio. Proporciona anells amb límit, intercanvis de capacitat 1, cues segmentades sense límit, així com anells i slab paginats sobre mapes de memòria compartida. El costat de despertar ofereix banderes de tres estats, retrocés conscient de la topologia, esperes per adreça dins del procés, i actuadors de futex entre processos i wait-on-address.

Les cues mateixes només fan servir operacions atòmiques; l'aturada i el despertar recorren a crides de sistema de la plataforma, i, en sistemes sense primitives d'espera per adreça, es rege a una taula de galledes de variables de condició dins del procés. Els anells, cues d'una sola ranura i cues segmentades dins del procés convergeixen uniformement a la interfície `RawQueue`, de manera que el selector i la lògica d'espera no han de distingir el tipus concret de cua.

## Avaluació del rendiment

${ ./bench.md }

## Característiques principals

- Aïllament de línies de caché: `CachePad` s'alinea segons la mida de línia de caché de l'arquitectura objectiu (128 bytes per a x86_64, aarch64, arm64ec i powerpc64); el cursor del productor i el del consumidor resideixen en línies diferents per evitar la fals compartiment.
- Anells amb límit: els arrays de ranures de `SpscRing`, `MpscRing` i `MpmcRing` es disposen segons la capacitat lògica; els números de bitllet salten les posicions no utilitzades al final de cada volta, i el productor no llegeix el cursor del consumidor en el camí ràpid. `SpscRing` i `LazySpscRing` admeten insercions i extraccions en massa; `MpscRing` admet extraccions en massa; `LazySpscRing` no reserva memòria de ranures abans de la primera escriptura.
- Intercanvi d'una sola ranura: `OneSpsc` utilitza una única ranura i una paraula d'estat atòmica; `OneMpsc` i `OneMpmc` utilitzen dues ranures i números de bitllet; la capacitat lògica és fixa en 1, les dades s'emmagatzemen de manera inline i no es reserva memòria al heap.
- Cues segmentades: `SpscSeg`, `MpscSeg` i `MpmcSeg` no tenen límit de capacitat; els missatges s'organitzen en blocs, els blocs ja llegits passen a un grup de reserva i, en estat estable, no es crida repetidament l'assignador.

  Cada ranura dins d'un bloc porta els estats `WRITE`, `READ` i `DESTROY`, i l'últim lector recupera el bloc sencer.

  Els productors reclamen números de bitllet mitjançant CAS; el productor que reclama l'última ranura disponible d'un bloc instal·la el bloc següent abans d'escriure-hi el valor, de manera que el consumidor no es salti blocs ja recuperats quan busqui el bloc següent.

  Els consumidors de `MpscSeg` només llegeixen les ranures ja publicades; els consumidors de `MpmcSeg` primer reclamen un número de bitllet i després esperen que el productor corresponent hi escrigui el valor.

  Per a MPMC sense límit també hi ha `MpmcShardSeg`, que separa les dades per fils del productor: cada canal és una cua segmentada independent, amb el seu propi protocol complet de recuperació; els productors i els consumidors ja no competeixen per la mateixa línia de números de bitllet, i els consumidors escanejen només els canals utilitzats mitjançant un mapa de bits `used`.

  Els canals s'instal·len sota demanda i cadascun només emmagatzema en caché uns quants blocs de reserva; els canals no utilitzats no reserven blocs de missatges.
- Banderes de despertar: `AwakeFlag` manté els tres estats `IDLE`, `NOTIFIED` i `AWAKE`; `mark_notified` retorna directament si l'objectiu ja està despert, espera que es concreti la reclamació si detecta que el despertar d'una altra entitat encara és en tràmit, i, si es retira, torna a reclamar i inicia una crida de sistema; `reset_to_idle` competeix per recuperar un despertar que estigui en curs amb el son, evitant que es perdi cap despertar.
- Porta de son unificada: `SleepGate` agrupa l'estat de control, el farciment de línies de caché i els parells `light_barrier` / `heavy_barrier`, perquè el selector, el nucli d'execució i el bucle de UI el comparteixin. Els estats són `IDLE`, `ARMED`, `PENDING` i `SIGNALED`: després de reclamar, s'atura primer a `PENDING`; només si el despertar té èxit passa a `SIGNALED`, i en cas de fracàs torna a `ARMED`, de manera que qui vegi una reclamació en tràmit esperarà que es concreti, en lloc de considerar notificat un despertar que no s'ha lliurat. Quan el despertar falla, `AwakeFlag` retira el bit `NOTIFIED`, de manera que el reintent no quedi bloquejat per la marca pròpia anterior.
- Intercanvi d'un sol intent: `oneshot` publica el valor i desperta mitjançant una única `fetch_or`, i el receptor el pot obtenir amb una sola lectura; els wakers asíncrons s'emmagatzemen inline i les consultes repetides no els clonen; admet consultes asíncrones, recepció no bloquejant, cancel·lació per part del receptor i tancament basat en `drop`.
- Retrocés i aturada: `Backoff` i `BackoffCfg` avancen segons dos nivells de pressupost, espinada i cessió del temps; els valors predeterminats es trien segons l'arquitectura i el nombre de CPU disponibles, i `set_cfg` pot substituir la configuració global. El mòdul `park` proporciona `wait`, `wait_timeout`, `wake_one` i `wake_all` dins del procés, així com `Doorbell`, amb barreres asimètriques aparellades.
- Interfície de cua bàsica: `RawQueue` unifica les operacions d'inserció, extracció i consulta de longitud i capacitat; `RawSelectQueue` utilitza `try_select` per obtenir un token i `read_token` per moure els elements; les implementacions MPMC reserven la ranura durant la fase de selecció.
- L'empremta del format del capçal de memòria compartida es calcula localment amb FNV-1a; els anells compartits i els slab no fan servir cap biblioteca de hash; `ihash` només s'utilitza per emmagatzemar en caché la taula d'espera dels semàfors anomenats de Windows.
- Espera entre processos: `OsSharedPark` implementa `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS utilitza `os_sync_wait_on_address`, mentre que Linux utilitza `FUTEX_WAIT_BITSET` i un termini basat en el rellotge monòton. `ShmParkTable` i `ShmParkCtx` col·loquen la taula de recompte d'esperes en el mapa compartit i converteixen els desplaçaments segons l'adreça base del mapa.
- Anells i slab de memòria compartida: `ShmSpscRing` i `ShmMpscRing` representen els punters interns com a desplaçaments de bytes respecte de l'adreça base del mapa, cosa que permet adjuntar-los a adreces virtuals diferents en processos diferents; `ShmPagedSlab` ofereix lectures instantànies mitjançant pàgines de mida fixa, mapes de bits i seqlock generacionals.

## Control de funcionalitats

- `default`: activa simultàniament `std` i `shm`.
- `std`: activa també `hio_trait/std`, `thiserror?/std`, `libc` i, només per a objectius Windows, `ihash`. Afegeix espera per adreça dins del procés i campanetes (`park`, `Doorbell`, `OsSharedPark`), intercanvi d'un sol intent amb `oneshot`, conversió de `ShmError` a `std::io::Error`, i configuració de retrocés detectada segons el nombre de CPU; la taula d'espera dels semàfors anomenats de Windows utilitza `ihash`.
- `shm`: s'hi incorpora `thiserror`. S'hi afegeixen `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` i `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: activa `std` per associació. S'hi afegeixen comptadors de retrocés i lectures inflight a nivell de fil (`spin_stat::Stats`, `take` i `record_*`), perquè les eines de mesura puguin atribuir l'espera al fil; els comptadors del selector es troben a `hio_chan::spin_stat`. Desactivat per defecte; quan s'activa, cada pas de retrocés afageix algunes instruccions.

Amb `std` desactivat (`--no-default-features`), el paquet s'compila sencer amb `#![no_std]` + `alloc`: els anells intra-process, les cues de buitta única, les cues segmentades, `Backoff`, `AwakeFlag` i `ShmParkTable`/`ShmParkCtx` segueixen disponibles; la fase de cessament del retrocés es redueix a `core::hint::spin_loop()` i les barreres utilitzen només tanques de maquinari pur (`fence`); s'eliminen `park`, `Doorbell`, `OsSharedPark` i la conversió a `std::io::Error`. Si a més es desactiva `shm`, també s'eliminen els anells de memòria compartida, el slab de memòria compartida, `ShmError` i la dependència de `thiserror`; en aquest cas, l'arbre de dependències no conté `std`, `libc` ni `windows-sys`.

## Disposició dels fitxers

Només les implementacions que s'han de referenciar per camí extern conserven `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); la resta de mòduls són privats, i els elements públics s'exporten de forma plana des de l'arrel del crate.

- `src/lib.rs`: declaracions de mòduls, control per característiques i exportacions públiques.
- `src/raw.rs`: trait `RawQueue` i `RawSelectQueue`.
- `src/pad.rs`: envoltador d'alineació de línia de cau `CachePad`.
- `src/lap.rs`: operacions de números de tiquet i mapeig de buites per a anells acotats.
- `src/heap.rs`: reducció del lot de recollida de la pila sota glibc, per evitar que cada alliberament desencadeni una trucada a `malloc_trim`.
- `src/shm_util.rs`: auxiliars d'alineació, càlcul de disposició i validació de límits per a la zona compartida.
- `src/spsc_ring.rs`: anell SPSC acotat i variant amb assignació diferida.
- `src/mpsc_ring.rs`: anell MPSC acotat.
- `src/mpmc_ring.rs`: anell MPMC acotat.
- `src/turn_ring.rs`: anell de números de tiquet compartit entre `MpscRing` i `MpmcRing`, tipus intern, no s'exporta cap a fora.
- `src/seg_spare.rs`: pou de blocs de reserva `SparePool` i protocol de bloc `SpareBlock` per a la cua segmentada, tipus intern.
- `src/one.rs`: cues SPSC, MPSC i MPMC de capacitat 1.
- `src/seg_spsc.rs`: cua segmentada SPSC il·limitada.
- `src/seg_mpsc.rs`: cua segmentada MPSC il·limitada, cadena única de tiquets, FIFO global entre productors.
- `src/seg_shard.rs`: mecanisme de carrils compartit entre cues MPSC i MPMC dividides per carril: cau del carril de fil, taula d'instal·lació diferida, competició en la primera instal·lació, reciclatge de blocs de reserva, exploració per mapa de bits i destrucció (característica `std`).
- `src/seg_mpsc_shard.rs`: variant il·limitada MPSC dividida per fil de productor, cada carril amb una `MpscSeg` independent, FIFO dins el mateix fil, sense ordre entre fils (característica `std`).
- `src/seg_mpmc.rs`: cua segmentada MPMC il·limitada, cadena única de tiquets, FIFO global entre productors.
- `src/seg_mpmc_shard.rs`: variant il·limitada MPMC dividida per fil de productor, cada carril amb una `MpmcSeg` independent, el consumidor explora tots els carrils; FIFO dins el mateix fil, sense ordre entre fils (característica `std`).
- `src/awake.rs`: indicador de despertada de tres estats.
- `src/sleep_gate.rs`: porta de son `SleepGate`, amb l'estat de reclamació en curs `PENDING`.
- `src/oneshot.rs`: transmissió unidireccional d'un únic valor `OneshotTx`, `OneshotRx` i `oneshot` (característica `std`).
- `src/backoff.rs`: retrocés per espín i cessament.
- `src/park.rs`: espera per adreça intra-process, despertada i campana (característica `std`).
- `src/barrier.rs`: barreres de memòria als límits de despertada, dividides en quatre grups.
  - Parells asimètrics: `light_barrier`, `heavy_barrier`, `light_barrier_free`. A Linux, en registrar `membarrier` expedited, el camí calent no requereix cap tanca de maquinari; a Windows, s'utilitza `compiler_fence` i el camí fred `FlushProcessWriteBuffers`; `light_barrier_free` informa si el mig lleuger local està exempt de tanca de maquinari, perquè el cridant pugui triar entre els dos protocols.
  - SC simètric: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Auxiliars de sondeig després d'RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Tanca de park: `park_fence`.
- `src/park_shared.rs`: controlador `SharedPark` inter-process (característica `std`) i taula de espera compartida disponible sense `std`.
- `src/shm_ring.rs`: anells SPSC i MPSC de memòria compartida (característica `shm`).
- `src/shm_slab.rs`: slab paginat de memòria compartida (característica `shm`).
- `src/spin_stat.rs`: comptadors de retrocés i lectures inflight a nivell de fil (característica `spin-stats`).
- `src/error.rs`: `ShmError` (característica `shm`).

## Ús i interfície

Els bucles, les cues d'una sola ranura i les cues segmentades dins d'un procés implementen tots `hio_queue::RawQueue`. Els mètodes dels extrems d'empenta i extracció són `unsafe`: qui els invoca ha de garantir que cada cua només tingui el nombre permès de productors i consumidors: un productor i un consumidor per a SPSC, múltiples productors i un consumidor per a MPSC, i qualsevol nombre per a MPMC. `len`, `cap`, `is_empty` i `is_full` són cursor de només lectura i es poden compartir de manera segura. Els marcadors `MultiProducer` i `MultiConsumer` indiquen que la cua admet múltiples productors o consumidors; els canals de nivell superior fan servir aquesta informació per limitar la clonació dels manegadors dels extrems. `LazySpscRing` només implementa `RawQueue`; la resta de bucles amb límit, cues d'una sola ranura i cues segmentades implementen també `RawSelectQueue` perquè el selector pugui obtenir dades en dues fases.

### Bucle amb límit

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SEGURETAT: aquest exemple té un únic productor i un únic consumidor.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

La versió completa i executable es troba a `examples/queue_basic.rs` (també demostra el lliurament d'una sola ranura i les cues segmentades).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` i `MpmcRing::new(cap)` creen cues amb una capacitat lògica de `cap`.

`SpscRing` i `LazySpscRing` ofereixen `unsafe push_batch` i `unsafe pop_batch`; `MpscRing` ofereix `unsafe pop_batch` (qui l'invoca ha de ser l'únic consumidor). En SPSC, `unsafe pop_batch_mapped` continua avançant el cursor del consumidor encara que el tancament de mapeig provoqui un panic; les ranures ja extretes no es tornen a llegir. El tancament de mapeig no ha d'invocar el mateix bucle. `LazySpscRing` no assigna l'array de ranures abans de la primera escriptura, i `is_allocated` informa d'aquest estat.

`MpscRing` i `MpmcRing` comparteixen el bucle intern de números de torn `TurnRing`, que localitza les ranures segons el número de torn. Publica els elements mitjançant marcadors de ranura `Release` i utilitza barreres asimètriques (una barrera lleugera per als productors i una barrera més forta per als consumidors en espera), compatibles amb la detecció de cues buides del selector. El costat consumidor de `MpscRing` només escriu en la seva pròpia paraula de memòria cau i no executa CAS.

### Lliurament d'una sola ranura i cues segmentades

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SEGURETAT: aquest exemple té un únic productor i un únic consumidor.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` i `OneMpmc::new()` no accepten cap capacitat: la capacitat lògica està fixada en 1, i l'estat i les ranures queden integrats directament en l'estructura.

`SpscSeg::new()`, `MpscSeg::new()` i `MpmcSeg::new()` creen cues sense límit. `push` no retorna cap error, però és `unsafe`, de manera que qui l'invoca ha de ser l'únic productor; `try_pop` exigeix igualment un únic consumidor. `trim_spare` allibera els blocs del grup de reserva i retorna-ne la quantitat.

### Despertar, retrocés i espera

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Remitent: si el destí ja està despertat, retorna true i no cal cap crida al sistema; si el despertar en tràmit encara no s'ha resolt, el remitent inicia ell mateix la crida al sistema
let already_awake = flag.mark_notified();
// Cicle del destí: publica IDLE i retorna si hi ha algun despertar concurrent
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

La versió completa i executable es troba a `examples/wake_backoff.rs`.

`new` d'`AwakeFlag` retorna l'estat `AWAKE`; `set_awake` esborra les notificacions pendents, i `reset_to_idle` publica `IDLE` abans d'entrar en espera. `mark_notified` registra el despertar i informa si calia una crida al sistema: retorna true si el destí ja estava despert; si només hi ha el bit `NOTIFIED`, vol dir que la crida d'un altre remitent encara és en tràmit. En aquest cas, primer fa un bucle d'espera amb límit per cedir l'execució i esperar que es resolgui; si el destí passa a `AWAKE`, considera que la notificació s'ha lliurat; si es retira la reclamació, la torna a fer i retorna false, perquè qui l'invoca iniciï la crida al sistema.

`BackoffCfg::new(spin_limit, yield_limit)` estableix el pressupost; `Backoff::new` utilitza la configuració global actual, `with_cfg` utilitza una configuració explícita, `with_profile` rep un `HardwareProfile` per deduir les profunditats de bucle i de cessió, i `for_selector_wait` es fa servir per a l'espera bloquejada del selector. `spin`, `snooze` i `yield_now` fan avançar la seqüència; `is_done` informa que s'ha esgotat el pressupost, i `reset` reinicia el compte. `set_cfg` substitueix la configuració a nivell de procés, i `active_cfg` retorna la configuració vigent.

Les operacions `wait`, `wait_timeout`, `wake_one` i `wake_all` del mòdul `hio_queue::park` actuen sobre un `AtomicU32`. `Doorbell` ofereix `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` i `park_until`.

### Interfície de cues primitives

`RawQueue` defineix `Item` i `IS_BOUNDED`, i ofereix els mètodes següents:

- `unsafe try_push_ptr`: mou un element des d'un punter; si té èxit, la propietat passa a la cua.
- `unsafe try_push` i `unsafe try_push_one`: empenten un element per valor i, si fallen, retornen el valor original; qui els invoca ha de ser un productor permès per a la cua. `try_push_one` només fa una comprovació: si el bucle és ple, falla immediatament sense executar el bucle d'espera amb marge per als emissors bloquejats. Es fa servir per als enviaments asíncrons i perquè `try_send` gestioni pel seu compte el pressupost de reintents.
- `unsafe try_pop` i `unsafe try_pop_final`: extreuen un element; qui els invoca ha de ser un consumidor permès per a la cua. L'últim es fa servir perquè les rutes d'espera i selecció puguin tornar a comprovar l'estat.
- `len`, `cap`, `is_empty` i `is_full`: consulten la longitud i la capacitat; en les cues sense límit, `cap` retorna `None`.

`RawSelectQueue` afegeix `Token` i `CLAIM_ON_SELECT`, i ofereix:

- `unsafe try_select`: intenta seleccionar el següent element llegible i retorna un token; si `CLAIM_ON_SELECT` és true, també reserva la ranura.
- `unsafe read_token`: extreu l'element corresponent al token.
- `unsafe drop_token`：descarta el token d'ocupació de lloc no llegit；cal cridar-lo quan `CLAIM_ON_SELECT` és true。

`MpmcRing`, `OneMpmc`, `MpmcSeg` i `MpmcShardSeg` tenen `CLAIM_ON_SELECT` en true; la resta d'implementacions ho tenen en false.

`CachePad<T>` alinia el valor a la mida d'una línia de caché; es construeix amb `CachePad::new`; els camps públics porten directament el valor intern.

### Espera entre processos

`OsSharedPark` implementa `wait_u32`, `wake_one` i `wake_all` de `hio_trait::SharedPark`. macOS resol `os_sync_wait_on_address` mitjançant `dlsym`; Linux utilitza `FUTEX_WAIT_BITSET` amb un termini de caducitat del rellotge monòton; Miri utilitza una taula intraprocés; la resta de sistemes retorna `Unsupported`. La taula intraprocés agrupa per seaus segons el hash de la direcció; `wake_one` desperta tot el seu; els altres expectants del seu verifiquen el seu valor i es reparken; les adreces en conflicte no perden l'alerta.

`ShmParkTable<BUCKET>` és la taula de comptadors d'espera situada a la capçalera de la zona compartida, que conté `magic`, `region_hash` i `wait_cnt_li`; s'initialitza amb `init_in_place(region_hash)`. El mot de cada seu col·loca l'època de rotació als 16 bits alts i el comptador d'espera de l'època actual als 16 bits baixos. L'espera entre processos de Windows rota 16 semàfors anomenats segons `epoch & 15`; adreces diferents dins del mateix seu no s'roben l'alerta mútuament.

`ShmParkCtx::new(table, base_addr)` associa la taula d'espera a la direcció base de la mapeig del procés actual; `rel_offset` converteix una adreça atòmica en un desplaçament dins la mapeig. A Windows, aquest context manté les manilles dels semàfors anomenats oberts per a l'espera entre processos; es tanquen de manera unificada amb `CloseHandle` en destruir el context, i ja no hi ha cap cau permanent a nivell de procés.

### Anells de memòria compartida i estructures de pàgines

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

Es pot trobar una versió completa i executable a `examples/shm_ring.rs`.

La direcció base de la zona compartida de `ShmSpscRing` i `ShmMpscRing` està alineada com a mínim a 128 bytes; `ShmRingHdr`, `ShmProducerLine` i `ShmConsumerLine` es troben als desplaçaments 0, 128 i 256 respectivament. El tipus d'element dels dos anells requereix `Copy`; `ShmPagedSlab` requereix `ShmPlain`, és a dir, un tipus `Copy` sense padding, sense punteros i amb qualsevol patró de bits vàlid; s'han implementat els escalars i les matrius. `usize` i `isize` s'usen amb la mateixa amplada de mot a ambdós costats; en compartir entre arquitectures cal emprar tipus d'amplada fixa.

Els structs personalitzats amb `#[repr(C)]` poden implementar-ho ells mateixos quan els camps no tenen padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Els camps estan compactes sense padding; tots els patrons de bits enter són vàlids.
unsafe impl ShmPlain for Row {}
```

Construcció i adjunció:

- `required_byte_len(cap)` retorna el nombre exacte de bytes.
- `init_in_slice` inicialitza dins d'un tall de dades escriptura.
- `unsafe init_raw` inicialitza sobre un punter de mapeig cru.
- `unsafe attach_raw` i `unsafe attach_shm` s'adhereixen a un mapeig ja inicialitzat; `attach_shm` rep `hio_trait::ShmRegion`.

`ShmSpscRing` ofereix `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` i `cap`. `ShmMpscRing` ofereix `try_push`, `try_pop`, `len`, `is_empty` i `cap`.

L'anell SPSC aïlla l'estat del productor i el del consumidor; és adequat per assignar un anell per PID de procés de treball. L'anell MPSC assumeix confiança mútua entre productors: si un productor es trenca després d'haver reclamat `tail` però abans de publicar `slot.turn`, el consumidor s'aturarà en aquest lloc no completat.

`ShmPagedSlab<T: ShmPlain>` reparteix llocs dins d'una zona premapejada fixa; ofereix `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` i `for_each_live`.

Si el tancament de `update` entra en pànic, el lloc restaura l'estat `TAG_LIVE` previ a la actualització; la càrrega no s'ha modificat i la manilla antiga continua sent vàlida. Un lloc ja assignat repara els bits del mapa de bits esborrats per error per un `free` retardat.

Si l'escriptor es trenca a mitges de `alloc` o `update`, el lloc roman permanentment en estat d'escriptura: `free`, `update` i `try_read_snapshot` fallen sempre per a ell, i el lloc ja no s'assignarà més. El límit de trenca del costat de l'anell està documentat a la documentació del mòdul de `src/shm_ring.rs`; el costat del slab és aquest punt.

L'estat del lloc s'indica amb `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` i `TAG_RETIRED`; quan la generació arriba a `SHM_GEN_MAX`, el lloc es jubila permanentment. `ShmHandle` empaqueta el número de pàgina, el número de lloc i la generació; ofereix `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` i `from_u64`.

`ShmError` inclou `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` i `SlabFull`. `ShmSlabHdr` és l'estructura de capçalera del slab que s'exporta; l'estructura de lloc no s'exporta externament.

## Detall de les proves de rendiment

${ ./bench/detail.md }
