# hio_queue

Componentes de filas sen bloqueo e de memoria compartida entre procesos do tempo de execución de hio. Ofrece aros acoutados, entrega de capacidade 1, filas segmentadas sen límite, e aros e placas paginadas sobre mapas de memoria compartida. No lado do desprego ofrece bandeirolas de tres estados, retroceso consciente da topoloxía, espera por enderezo dentro do proceso, e condutores de futex e wait-on-address entre procesos.

A propia fila só emprega operacións atómicas; o parking e o desprego fanse mediante chamadas ao sistema da plataforma, e nos sistemas sen primitivas de espera por enderezo retroceden a táboas de fíos de condición dentro do proceso. Os aros, os slots de capacidade 1 e as filas segmentadas dentro do proceso unifícanse baixo a interfaz `RawQueue`; a lóxica do seletor e da espera non precisa distinguir tipos concretos de fila.

## Avaliación do rendemento

${ ./bench.md }

## Características principais

- Aislamento de liñas de caché: `CachePad` alínase á liña de caché da arquitectura obxectivo (x86_64, aarch64, arm64ec, powerpc64 son de 128 bytes); os cursores de produtor e consumidor están en liñas diferentes, evitando a falsa compartición.
- Aros acoutados: os arrays de slots de `SpscRing`, `MpscRing` e `MpmcRing` organízanse segundo a capacidade lóxica; os números de ticket omiten as posicións de cola non usadas en cada xiro, e os produtores non leen o cursor do consumidor na ruta rápida. `SpscRing` e `LazySpscRing` admiten envío e extracción en lote; `MpscRing` admite extracción en lote; `LazySpscRing` non reserva memoria de slots antes do primeiro escrito.
- Entrega de slot único: `OneSpsc` usa un slot e unha palabra de estado atómica; `OneMpsc` e `OneMpmc` usan dous slots e números de ticket; a capacidade lóxica é fixa en 1, o almacenamento é en liña, sen reserva de montón.
- Filas segmentadas: `SpscSeg`, `MpscSeg` e `MpmcSeg` teñen capacidade sen límite; as mensaxes organízanse por bloques; os bloques leídos pasan ao pool de reserva; en estado estable non se chama repetidamente ao asignador.

  Cada slot dentro dun bloque ten os estados `WRITE`, `READ` e `DESTROY`; o último lector recolle o bloque completo.

  O produtor reclama o número de ticket mediante CAS; o produtor que reclama o último slot dispoñible dentro dun bloque instala o bloque sucesor antes de escribir o valor, de modo que o consumidor non salte bloques xa recollidos ao buscar o bloque sucesor.

  Os consumidores de `MpscSeg` só leen slots publicados; os consumidores de `MpmcSeg` primeiro reclaman o número de ticket e despois agardan a que o produtor correspondente escriba o valor.

  O MPMC sen límite ten ademais `MpmcShardSeg`, particionado por fío de produtor: cada carril é unha fila segmentada independente que conserva o protocolo completo de recollida; os produtores e consumidores xa non contenden pola mesma liña de números de ticket, e os consumidores escanean só os carrís usados mediante o mapa de bits `used`.

  Os carrís instálanse a demanda; cada un só garda un pequeno número de bloques de reserva; os carrís non usados non reservan bloques de mensaxes.
- Bandeirolas de desprego: `AwakeFlag` mantén os tres estados `IDLE`, `NOTIFIED` e `AWAKE`; `mark_notified` devolve directamente se o obxectivo xa está despierto; se hai un desprego doutro en curso, primeiro agarda a que a reclamación se consolide; ao rescindir, reclámase de novo e iníciase a chamada ao sistema; `reset_to_idle` devolve o desprego que compite co sono, evitando a perda de despregos.
- Porta de sono unificada: `SleepGate` concentra o estado de control, o recheo da liña de caché e o pareamento de `light_barrier` / `heavy_barrier` nun só lugar, para que o seletor, o núcleo do tempo de execución e o bucle da UI o compartan. Os estados son `IDLE`, `ARMED`, `PENDING` e `SIGNALED`: despois de reclamar, primeiro quédase en `PENDING`; só se pon `SIGNALED` cando o desprego ten éxito; en caso de fallo, volve a `ARMED`; polo tanto, a parte que ve unha reclamación en curso agarda a que se consolide, en vez de tratar un desprego non entregado como xa notificado. `AwakeFlag` rescinde o bit `NOTIFIED` cando o desprego falla, de modo que o novo intento non se vea bloqueado pola propia marca anterior.
- Entrega dun só uso: `oneshot` publica o valor e o desprego cunha única `fetch_or`; o receptor pódese levar cunha soa lectura; o waker asíncrono gardase en liña, o sondeo repetido non clona de novo, e adímite sondeo asíncrono, recepción sen bloqueo, cancelación no receptor e peche baseado en drop.
- Retroceso e parking: `Backoff` e `BackoffCfg` avanza por un presupuesto de dous niveis, xiro e cesión; os valores por defecto elíxense segundo a arquitectura e o número de CPU dispoñibles; `set_cfg` pode sobrescribir a configuración global. O módulo `park` proporciona `wait`, `wait_timeout`, `wake_one` e `wake_all` dentro do proceso, e `Doorbell` con barreiras asimétricas emparelladas.
- Interfaz de fila en bruto: `RawQueue` unha o envío, a extracción, a consulta de lonxitude e capacidade; `RawSelectQueue` usa `try_select` para obter un token e `read_token` para mover elementos; a implementación MPMC reserva slots na fase de select.
- A pegada do layout da cabeza de memoria compartida calcúlase con FNV-1a local; os aros e as placas compartidos non usan bibliotecas de hash; `ihash` só se emprega na caché da táboa de espera de semáforos con nome en Windows.
- Espera entre procesos: `OsSharedPark` implementa `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); en macOS úsase `os_sync_wait_on_address`; en Linux úsanse `FUTEX_WAIT_BITSET` e o prazo no reloxo monótono. `ShmParkTable` e `ShmParkCtx` colocan a táboa de contadores de espera no mapa compartido e converteñen os desprazamentos segundo o enderezo base do mapa.
- Aros e placas de memoria compartida: `ShmSpscRing` e `ShmMpscRing` representan os punteiros internos como desprazamentos en bytes respecto ao enderezo base do mapa, e poden anexarse a enderezos virtuais distintos en procesos diferentes; `ShmPagedSlab` ofrece lecturas de instantánea mediante páxinas fixas, mapa de bits e seqlock por xeración.

## Control por características

- `default`: activa tanto `std` como `shm`.
- `std`: activa ademais `hio_trait/std`, `thiserror?/std`, `libc` e (só para obxectivo Windows) `ihash`. Engade a espera por enderezo dentro do proceso e o portazo (`park`, `Doorbell`, `OsSharedPark`), a entrega dun só uso de `oneshot`, a conversión de `ShmError` a `std::io::Error`, e a detección da configuración de retroceso segundo o número de CPU; a táboa de espera de semáforos con nome en Windows usa `ihash`.
- `shm`: Introduce `thiserror`. Agádanse `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` e `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Actívase tamén `std`. Agádanse contadores locais de fío de retiro e de lectura inflight (`spin_stat::Stats`, `take` e `record_*`), para que as ferramentas de medición poidan atribuír a espera a cada fío; os contadores do selector están en `hio_chan::spin_stat`. Desactivado por defecto; ao activalo, cada paso de retiro engade unhas poucas instrucións adicionais.

Ao desactivar `std` (`--no-default-features`), todo o crate compílase con `#![no_std]` + `alloc`: os aneis de proceso, as colas de slot único, as colas segmentadas, `Backoff`, `AwakeFlag` e `ShmParkTable`/`ShmParkCtx` siguen dispoñibles, a fase de cesión do retiro dégrádase a `core::hint::spin_loop()`, e as barreiras usan `fence` puramente por hardware; `park`, `Doorbell`, `OsSharedPark` e as conversións a `std::io::Error` elimínanse. Se ademais se desactiva `shm`, tamén se eliminan os aneis de memoria compartida, o slab de memoria compartida, `ShmError` e a dependencia de `thiserror`; entón a árbore de dependencias non contén `std`, `libc` nin `windows-sys`.

## Disposición de ficheiros

Só as implementacións referenciadas externamente por camiño conservan `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); o resto dos módulos son privados, e os elementos públicos exportanse uniformemente e aplanados desde a raíz do crate.

- `src/lib.rs`: declaracións de módulos, portazos de características e exportacións públicas.
- `src/raw.rs`: traits `RawQueue` e `RawSelectQueue`.
- `src/pad.rs`: envoltura de axuste a liña de caché `CachePad`.
- `src/lap.rs`: aritmética de números de ticket e mapeo de slots para aneis limitados.
- `src/heap.rs`: lotificación da recollida de heap baixo glibc, para evitar que cada liberación dispare un `malloc_trim`.
- `src/shm_util.rs`: axudas de axuste, cálculo de disposición e validación de límites para rexións compartidas.
- `src/spsc_ring.rs`: anel SPSC limitado e variante de asignación perezosa.
- `src/mpsc_ring.rs`: anel MPSC limitado.
- `src/mpmc_ring.rs`: anel MPMC limitado.
- `src/turn_ring.rs`: anel de tickets compartido por `MpscRing` e `MpmcRing`; tipo interno, non se exporta publicamente.
- `src/seg_spare.rs`: piscina de bloques de reserva `SparePool` e protocolo de bloques `SpareBlock` para colas segmentadas; tipo interno.
- `src/one.rs`: colas SPSC, MPSC, MPMC de capacidade 1.
- `src/seg_spsc.rs`: cola segmentada SPSC ilimitada.
- `src/seg_mpsc.rs`: cola segmentada MPSC ilimitada, cadea de tickets única, FIFO global entre produtores.
- `src/seg_shard.rs`: mecanismo de carreiras compartido entre colas partidas en carreiras de MPSC e MPMC: caché de carreiras por fío, táboa de instalación perezosa, contención na primeira instalación, recollida de bloques de reserva, escaneo de mapa de bits e destrución (característica `std`).
- `src/seg_mpsc_shard.rs`: variante partida por fío de produtor de MPSC ilimitada; cada carreira ten un `MpscSeg` independente, FIFO dentro do mesmo fío, sen orde entre fíos (característica `std`).
- `src/seg_mpmc.rs`: cola segmentada MPMC ilimitada, cadea de tickets única, FIFO global entre produtores.
- `src/seg_mpmc_shard.rs`: variante partida por fío de produtor de MPMC ilimitada; cada carreira ten un `MpmcSeg` independente, os consumidores escanean todas as carreiras; FIFO dentro do mesmo fío, sen orde entre fíos (característica `std`).
- `src/awake.rs`: bandeiño de despertar de tres estados.
- `src/sleep_gate.rs`: portazo de sono `SleepGate`, co estado de reclamación en curso `PENDING`.
- `src/oneshot.rs`: pasamento de valor único dunha soa vez `OneshotTx`, `OneshotRx` e `oneshot` (característica `std`).
- `src/backoff.rs`: retiro por xiro e cesión.
- `src/park.rs`: espera, despertar e campán por enderezo dentro do proceso (característica `std`).
- `src/barrier.rs`: barreiras de memoria nas fronteira de despertar, divididas en catro grupos.
  - Parellas asimétricas: `light_barrier`, `heavy_barrier`, `light_barrier_free`. En Linux, ao rexistrar `membarrier` expedito, o camiño quente ten cero cerchas de hardware; Windows usa `compiler_fence` máis o camiño frío `FlushProcessWriteBuffers`; `light_barrier_free` informa se a metade lixeira local está libre de cerchas de hardware, para que o chamante poida elixir entre os dous protocolos.
  - SC simétrico: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Auxiliares de sondeo posterior a RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Cercha de estacionamento: `park_fence`.
- `src/park_shared.rs`: condutor `SharedPark` entre procesos (característica `std`) e táboa de espera compartida dispoñible sen `std`.
- `src/shm_ring.rs`: aneis SPSC e MPSC de memoria compartida (característica `shm`).
- `src/shm_slab.rs`: slab paginado de memoria compartida (característica `shm`).
- `src/spin_stat.rs`: contadores locais de fío de retiro e de lectura inflight (característica `spin-stats`).
- `src/error.rs`: `ShmError` (característica `shm`).

## Uso e interfaces

Dentro dun proceso, os aros, as filas de slot único e as filas segmentadas implementan `hio_queue::RawQueue`. Os métodos de extremo de inserción e extracción son `unsafe`: a chamada debe garantir que cada fila só ten o número permitido de produtores e consumidores; SPSC un produtor un consumidor, MPSC múltiples produtores un consumidor, MPMC arbitrario. `len`, `cap`, `is_empty` e `is_full` son cursores só lectura, seguros de compartir. As filas marcadas `MultiProducer` e `MultiConsumer` permiten múltiples produtores ou consumidores, e a canle de alto nivel limita en consecuencia a clonación dos pomos de extremo. `LazySpscRing` só implementa `RawQueue`; os demais aros acoutados, filas de slot único e filas segmentadas implementan tamén `RawSelectQueue`, para que o selector execute a obtención en dous pasos.

### Aro acoutado

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Este exemplo é o único produtor e consumidor.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

A versión completa e executábel está en `examples/queue_basic.rs` (demostra tamén o traspaso de slot único e as filas segmentadas).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` e `MpmcRing::new(cap)` crean filas cunha capacidade lóxica de `cap`.

`SpscRing` e `LazySpscRing` ofrecen `unsafe push_batch` e `unsafe pop_batch`; `MpscRing` ofrece `unsafe pop_batch` (a chamada debe ser o único consumidor). `unsafe pop_batch_mapped` de SPSC avanza o cursor do consumidor aínda cando o peche de mapeo entra en panic; os slots extraídos non se leen de novo; o peche de mapeo non debe chamar de volta ao mesmo aro. `LazySpscRing` non asigna o array de slots ata a primeira escritura; `is_allocated` informa dese estado.

`MpscRing` e `MpmcRing` comparten o aro interno de billetes `TurnRing`, localizan os slots polo número de billete, publican elementos cun carimbo de slot `Release` e con barreiras asimétricas (barrera lixeira no lado do produtor, barreira pesada no lado do aparcamento), en parella coa detección de fila baleira do selector; o lado de consumo de `MpscRing` só escribe no seu propio campo de caché, sen CAS.

### Traspaso de slot único e filas segmentadas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Este exemplo é o único produtor e consumidor.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` e `OneMpmc::new()` non aceptan capacidade; a capacidade lóxica está fixa en 1, e o estado e o slot van enliñados na estrutura.

`SpscSeg::new()`, `MpscSeg::new()` e `MpmcSeg::new()` crean filas illimitadas. `push` non devolve fallo, pero é `unsafe`; a chamada debe ser o único produtor. `try_pop` require tamén un único consumidor. `trim_spare` libera os bloques do pozo de reserva e devolve a cantidade.

### Despertar, retroceso e aparcamento

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Remitente: devolve true cando o obxectivo xa está desperto, sen necesidade de chamada de sistema; se un despertar en tránsito non se completou, inícialle a chamada de sistema el mesmo
let already_awake = flag.mark_notified();
// Bucle do obxectivo: publica IDLE e devolve se existe un despertar en competencia con el
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

A versión completa e executábel está en `examples/wake_backoff.rs`.

`new` de `AwakeFlag` devolve o estado `AWAKE`; `set_awake` limpa a notificación pendente, `reset_to_idle` publica `IDLE` antes de adormecer. `mark_notified` rexistra o despertar e informa se esta vez se precisa chamada de sistema: cando o obxectivo está desperto devolve verdadeiro; se só está o bit `NOTIFIED`, indica que a chamada doutro remite segue en tránsito, fai unha espera xiratoria acoutada para que se complete; se o obxectivo pasa a `AWAKE`, considérase entregado; se o reclamo se revoga, revélase e devolve falso, e é a chamada quen inicia a chamada de sistema.

`BackoffCfg::new(spin_limit, yield_limit)` especifica o presuposto; `Backoff::new` usa a configuración global actual, `with_cfg` usa unha configuración explícita, `with_profile` acepta a profundidade de xiro e cesión derivada de `HardwareProfile`, e `for_selector_wait` úsase na espera bloqueante do selector. `spin`, `snooze` e `yield_now` avanzan a secuencia, `is_done` informa do agotamento do presuposto, e `reset` reinicia. `set_cfg` sobrescribe a configuración a nivel de proceso, e `active_cfg` devolve a configuración en vigor.

O módulo `hio_queue::park` opera sobre `AtomicU32` con `wait`, `wait_timeout`, `wake_one` e `wake_all`. `Doorbell` ofrece `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` e `park_until`.

### Interface de fila bruta

`RawQueue` define `Item` e `IS_BOUNDED`, e ofrece os seguintes métodos:

- `unsafe try_push_ptr`: move un elemento desde un punteiro; en caso de éxito, a propiedade transfírese á fila.
- `unsafe try_push` e `unsafe try_push_one`: inserción por valor; en caso de fallo devolve o valor orixinal; a chamada debe ser un produtor permitido para esa fila. `try_push_one` só proba unha vez: cando o aro está cheo, falla de inmediato sen executar a espera xiratoria de tolerancia para aro cheo que bloquearía o remite, para que o envío asíncrono e `try_send` xestionen o seu presuposto de reintento.
- `unsafe try_pop` e `unsafe try_pop_final`: extracción de elementos; a chamada debe ser un consumidor permitido para esa fila, e o segundo serva para a comprobación nas vías de espera e selección.
- `len`, `cap`, `is_empty` e `is_full`: consulta de lonxitude e capacidade; `cap` de filas illimitadas devolve `None`.

`RawSelectQueue` engade `Token` e `CLAIM_ON_SELECT`, e ofrece:

- `unsafe try_select`: intenta seleccionar o seguinte elemento lexible e devolve o token; cando `CLAIM_ON_SELECT` é true, reclama tamén o slot.
- `unsafe read_token`: extrae o elemento polo token.
- `unsafe drop_token`: descarta os tokens de ocupación de slot aínda sen ler; hai que chamalo cando `CLAIM_ON_SELECT` sexa true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` e `MpmcShardSeg` teñen `CLAIM_ON_SELECT` en true; as restantes implementacións teñeno en false.

`CachePad<T>` alinea os valores á liña de caché; constrúese mediante `CachePad::new`, e os campos públicos levan directamente o valor interno.

### Espera entre procesos

`OsSharedPark` implementa `wait_u32`, `wake_one` e `wake_all` de `hio_trait::SharedPark`. En macOS resólvese `os_sync_wait_on_address` mediante `dlsym`; en Linux úsase `FUTEX_WAIT_BITSET` cun límite de tempo no reloxo monótono; Miri emprega unha táboa intra-proceso; nos demais sistemas devólvese `Unsupported`. A táboa intra-proceso agrupa por hash do enderezo en cubos; `wake_one` desperta o cubo completo, e os demais esperaos do cubo revisan os seus valores antes de volver detérse; non se perde o desperte en enderezos en conflito.

`ShmParkTable<BUCKET>` é a táboa de contaxe de espera na cabeceira da zona compartida, con `magic`, `region_hash` e `wait_cnt_li`; `init_in_place(region_hash)` fai a inicialización. Cada palabra do cubo garda a epoch de rotación nos 16 bits altos e a contaxe de espera da epoch actual nos 16 bits baixos. A espera entre procesos en Windows rota 16 semáforos nomeados segundo `epoch & 15`; enderezos distintos no mesmo cubo non se rouba o desperte entre si.

`ShmParkCtx::new(table, base_addr)` vincula a táboa de espera coa base de mapeo do proceso actual; `rel_offset` converte o enderezo atómico nun desprazamento interno ao mapeo. En Windows, este contexto retén as manexas dos semáforos nomeados abertos para a espera entre procesos, que se pechan con `CloseHandle` ao destruirse o contexto; xa non hai caché permanente a nivel de proceso.

### Anéis de memoria compartida e estruturas de páxinas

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

Véxase `examples/shm_ring.rs` para unha versión completamente funcional.

A base da zona compartida de `ShmSpscRing` e `ShmMpscRing` está alineada a polo menos 128 bytes; `ShmRingHdr`, `ShmProducerLine` e `ShmConsumerLine` están nos desprazamentos 0, 128 e 256 respectivamente. Os dous anéis requiren que o tipo de elemento sexa `Copy`; `ShmPagedSlab` require `ShmPlain`, é dicir, un tipo `Copy` sen padding, sen punteros e no que calquera patrón de bits sexa válido; os escalares e vectores xa o implementan. `usize` e `isize` úsanse cun ancho de palabra igual en ambos os dous lados; ao compartir entre arquitecturas hai que usar tipos de ancho fixo.

Unha estrutura `#[repr(C)]` propia pódese implementar a un mesmo cando os campos non teñan padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: os campos están apretados sen padding e todos os patrones de bits dos enteiros son válidos.
unsafe impl ShmPlain for Row {}
```

Construción e anexo:

- `required_byte_len(cap)` devolve o número exacto de bytes.
- `init_in_slice` inicializa dentro dunha fatía escribible.
- `unsafe init_raw` inicializa sobre un punteiro de mapeo en bruto.
- `unsafe attach_raw` e `unsafe attach_shm` anexan sobre un mapeo xa inicializado; `attach_shm` recibe un `hio_trait::ShmRegion`.

`ShmSpscRing` ofrece `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` e `cap`. `ShmMpscRing` ofrece `try_push`, `try_pop`, `len`, `is_empty` e `cap`.

O anel SPSC illa o estado do produtor e do consumidor, ideal para usar un anel por PID de cada proceso de traballo. O anel MPSC asume confianza mutua entre os produtores: se un produtor colapsa despois de reclamar `tail` pero antes de publicar `slot.turn`, o consumidor detense nese slot incompleto.

`ShmPagedSlab<T: ShmPlain>` asigna slots nunha zona de mapeo fixo predeterminado, e ofrece `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` e `for_each_live`.

Se a closure de `update` sofre un panic, o slot restaurase ao estado `TAG_LIVE` previo á actualización; a carga non se altera e a manexa antiga segue sendo válida. Un slot xa asignado corrxe o bit da mapa de bits que un `free` tardío puidese ter limpo por erro.

Se o escritor colapsa a medio `alloc` ou `update`, o slot queda permanentemente en estado de escritura: `free`, `update` e `try_read_snapshot` fallan sempre sobre el, e xa non se asignará outra vez. A fronte de colapso do lado do anel está documentada na documentación do módulo de `src/shm_ring.rs`; a do lado do slab é esta nota.

O estado dos slots está marcado por `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` e `TAG_RETIRED`; unha vez que a xeración alcanza `SHM_GEN_MAX`, retírase permanentemente. `ShmHandle` empaceta o número de páxina, o número de slot e a xeración, e ofrece `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` e `from_u64`.

`ShmError` contén `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` e `SlabFull`. `ShmSlabHdr` é a estrutura de cabeceira do slab exportada; a estrutura de slot non se exporta externamente.

## Detalles das probas de rendemento

${ ./bench/detail.md }
