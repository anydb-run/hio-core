# hio_chan

Biblioteca de canals de hio: el mateix nucli de cua sense panderes proporciona simultàniament extrems bloquejants i extrems asíncrons.

La família estàtica es determina en crear el canal; els extrems es poden canviar de direcció amb còpia zero. Els nodes d'espera per a suspendre i despertar queden fixats en el futur o en el marc de pila del cridador, i la transmissió i recepció normals no assignen memòria de munt.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Nodes d'espera fixats a la pila: `SingleWait` s'inlina al nucli del canal; `WaitNode` actua directament com a camp de `RecvFut` i `SendFut`; la suspensió asíncrona i la suspensió bloquejant comparteixen el mateix automa d'estats, i la via d'espera no fa embalatge.
- Famílies estàtiques: `spsc`, `mpsc`, `mpmc` selegeixen en temps de compilació la implementació de cua, la cardinalitat de producció i consum i el registre d'espera; `Single` i `Multi` indiquen si el mànec es pot clonar i compartir entre fils.
- Interoperabilitat entre extrems bloquejants i asíncrons: les quatre combinacions de construcció cobreixen transmissió i recepció bloquejant, asíncrona i mixta; `into_async` i `into_blocking` transfereixen directament la propietat del nucli, sense copiar dades.
- Canal d'un sol ús amb una sola lectura i escriptura atòmica: `oneshot` determina la pertinença del nucli mitjançant les banderines de sortida pròpies del transmissor i del receptor; una volta completada no té operacions atòmiques al costat del receptor; `OneshotPool` reutilitza nuclis per evitar assignacions repetides.
- Difusió de tancament: `NullQueue` no porta missatges, només difuix que tots els transmissors s'han tancat; `CloseHandle` es pot clonar, i quan es desa l'últim mànec o s'executa `close` explícitament, es desperta el receptor.
- Grups d'espera compactes: `WaitGroup` empaqueta els bits d'espera, el nombre de guardians i el comptador de propietari en una sola paraula atòmica de 64 bits; `guard` i la destrucció del guardian executen cadascuna una actualització atòmica; `InlineWaitGroup` es pot incrustar directament.
- Primitives de selecció: `Select` utilitza un mapa de bits per registrar els esdeveniments d'arribada de fins a 64 canals; quan se supera aquest nombre, hi afegeix paraules de desbordament segons calgui. Admet esperes bloquejants i asíncrones; quan les ranures actives són del mateix tipus, l'exploració de tota la ronda es realitza dins d'una funció monomòrfica. `TypedSelect` fixa el tipus de l'extrem receptor a la signatura i, en temps d'execució, utilitza la mateixa selecció rotativa que `Select`; els paràmetres de tipus només serveixen per rebutjar extrems receptors heterogenis en temps de compilació. `Multiplex` buida canals homogenis segons el pes de cada canal.
- Canals del mateix fil: `*_local_async` retorna extrems `!Send`; el compilador garanteix que ambdós extrems es quedin al mateix fil, i el nucli tanca totes les tanques de despertada entre nuclis.
- Seleccioneu el protocol de despertada segons la plataforma i la capacitat: en construir els punts finals entre fils, el protocol es determina segons `barrier::light_barrier_free()` i la capacitat. Linux registra l'acceleració `membarrier`; a Windows, els punts finals de gran capacitat i sense límit segueixen un protocol asimètric de «canyó de maquinari zero en ruta calenta + una actualització a nivell de procés en el costat d'aturada»; per a capacitats petites (`cap <= ASYNC_SC_MAX_BOUND`, 256) i la resta de plataformes es manté un SC simètric; vegeu `shared::async_sc_bounded`.
- Integració de temps d'execució opcional: amb `rt` habilitat, la despertada del mateix nucli s'encua en una LIFO de 0 operacions atòmiques, el temporitzador reutilitza la roda de 4 KB, i un ganxó a 1 Hz recupera els blocs lliures de la cua segmentada.

## Control de característiques

- Construcció predeterminada (sense funcions): canals, punts finals de bloqueig i asíncrons, selecció de rutes, grups d'espera, canals d'un sol ús i difusió de tancament.
- `rt` (no predeterminat): incorpora [hio_exec](https://docs.rs/hio_exec); afegeix `send_timeout` i `recv_timeout` als punts finals asíncrons, així com `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` i la porta de despertada de la IU.
- `spin-stats` (no predeterminat): comptadors locals de fil per al selector (`spin_stat::Stats`, `take` i `record_*`) i reenvia `hio_queue/spin-stats`; el selector registra per fil el nombre de sondejos de ranura; quan està desactivat per defecte, el cost de comptatge és zero.

El mòdul `rt` és `pub(crate)` i no s'exposa cap a l'exterior; quan s'activa, només s'exporta `TrimSpare` des de l'arrel del crate; la porta de despertada d'UI s'exporta a través del mòdul `ui_wake` i `ChanUiGate`.

Els extrems asíncrons no depenen de `rt`: `send` i `recv` generen futurs sense embalatge; `send_with_timer` i `recv_with_timer` accepten qualsevol futur de temporització.

## Disposició de fitxers

- `src/lib.rs`: declaracions de mòduls, reexportació de tipus d'extrem i d'error, i els trait unificats `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipus d'error per a operacions de canal i temporitzacions.
- `src/block_tx.rs`: extrem de transmissió bloquejant `Tx`, `MTx` i `WeakTx`.
- `src/block_rx.rs`: extrem de recepció bloquejant `Rx`, `MRx`, `WeakRx` i vistes d'iterador.
- `src/async_tx.rs`: extrem de transmissió asíncrona `AsyncTx`, `MAsyncTx` i futur de transmissió sense embalatge `SendFut`.
- `src/async_rx.rs`: extrem de recepció asíncrona `AsyncRx`, `MAsyncRx` i futur de recepció sense embalatge `RecvFut`.
- `src/local.rs`: extrems del mateix fil `LocalTx`, `LocalRx` i futurs `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: constructor de productor únic i consumidor únic, així com alies de família `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: constructors per a múltiples productors i un únic consumidor, així com alias de tipus per a `Ring`, `One`, `Seg`, `SegFifo` i `Null`.
- `src/mpmc.rs`: constructors per a múltiples productors i múltiples consumidors, així com alias de tipus per a `Ring`, `One`, `Seg`, `SegFifo` i `Null`.
- `src/flavor.rs`: definicions de família estàtica `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: nucli `ChanShared`, aïlla la cua i el comptador de referències fredes en una línia de memòria cau de 128 bytes.
- `src/wait/`: registre d'espera `WaitReg`, node de bloqueig `BlockNode`, node asincrònic que es pot fixar a un futur `WaitNode` i `SingleWait` en línia.
- `src/wait_multi.rs`: registre d'espera múltiple `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` i `SelectRx`, amb entrada asincrònica i implementació de llocs.
- `src/typed.rs`: `TypedSelect` i `TypedToken`, embolcalls de tipus homogeni de `Select` que utilitzen paràmetres de tipus per fixar l'extrem receptor en temps de compilació.
- `src/sel_state.rs`: mapa de bits d'arribada sense panderes i estat d'espera compartits entre `Select` i `Multiplex`.
- `src/mux.rs`: `Multiplex` de buidada per lots ponderats, `Mux` i `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: canal d'un sol ús `OneshotTx`, `OneshotRx` i pool de nuclis `OneshotPool`.
- `src/null.rs`: cua de difusió de tancament sense bufera `NullQueue` i `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` i `WaitGuard`.
- `src/stream.rs`: auxiliars de carrera de temporització i estats de pol·linització reutilitzables de `AsyncStream` i `AsyncSink`.
- `src/rt.rs`: mòdul privat sota el tret `rt`, proporciona `TrimSpare` i gancs de recuperació de blocs inactius; només s'exporta `TrimSpare` des de l'arrel del crate.
- `src/ui_wake.rs`: `ChanUiGate`, la porta d'activació unidireccional de la interfície d'usuari sota la característica `rt`, reutilitza `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: mòdul de comptatge local de fil per al selector sota la funció `spin-stats` (`Stats`, `take` i `record_*`).
- `examples/basic.rs`: demostració completa de selecció de ruta bloquejant i conversió de bloquejant a asíncron.
- `examples/typed_select.rs`: demostració de selecció de ruta bloquejant amb `TypedSelect` de canals de tipus igual.
- `examples/mem_audit.rs`: compta la memòria permanent de canals lliures i informa esdeveniments d'assignació en tres seccions: després de la construcció, després d'una transmissió única i després de buidar.

## Ús i interfície

L'exemple sencer següent correspon a `examples/basic.rs`:

```rust
//! Demostració de hio_chan amb barreja bloquejant i asíncrona, selecció de Select i temporització de rt.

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
  // 1. MPSC bloquejant i Select multicanal entre fils del sistema operatiu.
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

  // 2. Productor bloquejant -> extrem de recepció asíncrona de hio_exec, amb temporització de roda de 4 KB.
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

La sortida de la demostració emet dues línies: `blocking select received: ["alpha", "beta"]` (l'ordre depèn de l'ordre dels dos fils de productor) i `hybrid async value: 42`. El segon segment requereix tenir la característica `rt` habilitada.

### Constructors

`hio_chan::spsc`, `mpsc`, `mpmc` exporten cadascú les següents funcions:

- `bounded_block(cap)`: anell acotat, extrem de transmissió bloquejant i extrem de recepció bloquejant.
- `bounded_async(cap)`: anell acotat, extrem de transmissió asíncrona i extrem de recepció asíncrona.
- `bounded_block_async(cap)`: anell acotat, extrem de transmissió bloquejant i extrem de recepció asíncrona.
- `bounded_async_block(cap)`: anell acotat, extrem de transmissió asíncrona i extrem de recepció bloquejant.
- `one_block()`, `one_async()`: cua d'entrega amb capacitat 1.
- `unbounded_block()`, `unbounded_async()`: cua segmentada sense límit.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variants FIFO globals de cua segmentada sense límit (`SegFifo`), que garanteixen l'ordre de recepció entre tots els productors i després del moviment del mànec entre fils mitjançant números de bitollet; el cost és que múltiples productors comparteixen una línia de bitollet. `mpmc` i `mpsc` ho proporcionen.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canals del mateix fil de `spsc` i `mpsc`, retornen `LocalTx` i `LocalRx`.
- `mpsc` i `mpmc` tenen també `null_block()`, `null_async()`: canals de difusió de tancament, retornen `CloseHandle` i l'extrem de recepció.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` i `new::<F, S, R>()`: construeixen punts d'extrem des d'un `Flavor` personalitzat; `build_sc` imposa el protocol de despertada en els dos extrems.

Els constructors retornen àlies de parells de punts d'extrem: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` i `AsyncBlockPair<F>`; `spsc` i `mpsc` tenen a més `LocalPair<F>` del mateix fil.

El `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` i `mpsc::unbounded_local_async()` és una cua sense límit dividida per fil de productor: les transmissions dins del mateix fil de productor són estrictament primer-entrada-primer-sortida, i no hi ha garantia d'ordre entre productors diferents. La divisió es basa al fil, no al mànec d'enviament; de manera que en moure un mànec `MTx` o `MAsyncTx` a un altre fil, els missatges anteriors d'aquest mànec poden rebre's després dels missatges emesos des del nou fil. Quan calgui mantenir l'ordre d'un sol mànec després del moviment entre fils, feu que el mànec enviï des d'un sol fil fix, o sincronitzeu les transmissions manualment.

Quan calgui ordre global, canvieu a `mpsc::unbounded_block_fifo()` o `mpsc::unbounded_async_fifo()` (`SegFifo`): manté una cadena de bitollet única, l'extrem de recepció veu els missatges de tots els productors en ordre d'enviament, i moure el mànec entre fils no desordena; el cost és que múltiples productors han de competar per la mateixa línia de memòria cau de bitollet per cada missatge, i el rendiment baixa amb el nombre de productors. Si la prioritat és el rendiment i només es depèn de l'ordre dins d'un sol fil, useu el `Seg` per defecte.

El `Seg` de `mpmc::unbounded_block()` i `mpmc::unbounded_async()` és igualment dividit per fil de productor: 16 carrils independents `MpmcSeg` processen cadascun múltiples productors i consumidors, i els consumidors escaneen per torn entre carrils. Primer-entrada-primer-sortida dins del mateix fil de productor, sense ordre entre productors diferents; l'efecte del moviment del mànec entre fils és el mateix que a `mpsc`. Quan calgui ordre d'un sol mànec entre fils o ordre global de bitollets, canvieu a `mpmc::unbounded_block_fifo()` i `mpmc::unbounded_async_fifo()` (`SegFifo`), que torna a una cadena única de `tail`/`head`, amb el cost de la competició de tots els fils per la mateixa línia de bitollet.

Les 16 carres de les dues variants per defecte de `Seg` es muntaran sota demanda, cadascuna només guarda 1/2 blocs de reserva; un canal buit manté aproximadament 1,2 KB (MPSC) i 0,9 KB (MPMC) permanents. Un sol carril de `SegFifo` és aproximadament 2,0 KB i 1,4 KB (càrrega `u64`). Els carrils no utilitzats no assignen blocs de missatges; cada carril de productor munta la carcassa i assigna el primer bloc a la primera transmissió (amb `u64`: carcassa 512 bytes, bloc 2072/1024 bytes); el consumidor escaneja segons el mapa de bits `used`, i un sol productor en un carril de número alt només s'explora un cop. Quan hi ha molts canals i pocs fils de transmissió, preferiu `Ring` o `SegFifo`.

### Extrems bloquejants

`Tx` i `MTx` proporcionen `try_send`, `send`, `send_timeout`, `send_batch` i `send_batch_vec`; `Rx` i `MRx` proporcionen `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` i `iter`.

Ambdós extrems tenen consulta d'estat: `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` converteix a extrem asíncron. El `downgrade` de `MTx` i `MRx` dona `WeakTx` i `WeakRx`; els mànecs febles no allarguen la vida del canal.

### Extrems asíncrons

`AsyncTx`, `MAsyncTx`, `AsyncRx` i `MAsyncRx` proporcionen `try_send`, `send`, `try_recv`, `recv`, `try_send_batch` i `try_recv_batch`, així com `send_with_timer` i `recv_with_timer`. Amb `rt` activat, hi ha a més `send_timeout`, `recv_timeout`, `bind_ui_wake` i `register_reclaim`. El `downgrade` de `MAsyncTx` i `MAsyncRx` retorna `WeakAsyncTx` i `WeakAsyncRx`; els manenys febles no allarguen el cicle de vida del canal.

`AsyncTx` i `AsyncRx` utilitzen un registre d'una única ranura d'espera; `send`, `recv` i les seves variants temporitzades prenen en préstec exclusivament `&mut self`, de manera que un mateix punt final només pot tenir un future penjat; `MAsyncTx` i `MAsyncRx` utilitzen un registre de múltiples esperadors i continuen emprant `&self`, per la qual cosa poden esperar simultàniament.

`AsyncStream` i `AsyncSink` prenen en préstec exclusivament `AsyncRx` i `AsyncTx` respectivament durant la construcció (`new(&mut rx)` i `new(&mut tx)`), i guarden l'estat dels futures entre iteracions perquè el bucle `select` pugui sondejar repetidament l'enviament i la recepció.

### Canals del mateix fil

Quan ambdós extrems es fan servir al mateix fil, les tanques del protocol de despertada són només un cost. Els constructors `spsc::bounded_local_async`, `mpsc::bounded_local_async`, etc. retornen `LocalTx` i `LocalRx`; el seu `PhantomData<Rc<()>>` fa que els extrems i els futurs generats per `send` i `recv` siguin `!Send`; el compilador rebutja el moviment entre fils i el nucli hi salta `sc_fence`, `light_barrier` i les tanques del cantó de parada.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dins del mateix fil es pot fer transmissió i recepció no bloquejant directament; fent-los alternats, mai es suspenden.
tx.try_send(1).expect("hi ha lloc");
assert_eq!(rx.try_recv().expect("ja ha ingressat a la cua"), 1);

// Quan l'anell està ple, el futur de send registra despertada, esperant que l'altre cost del mateix fil buidi.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` proporciona `try_send`, `send`, `try_send_batch` i consulta d'estat; `LocalRx` proporciona `try_recv`, `recv`, `try_recv_batch` i consulta d'estat. El `LocalTx` de `mpsc` es pot clonar dins del mateix fil; el de `spsc` no es pot clonar.

Els extrems del mateix fil no proporcionen transmissió i recepció bloquejant, `into_blocking`, mànecs febles, registre `Select` ni `register_reclaim`: aquestes interfícies passarien el nucli a un altre fil o introduirien fronteres entre fils, que confliguen amb la premissa sense tanques.

### Protocol de despertada

Els punts finals entre fils tenen dues vies de tancament amb arestes de Dekker; durant la construcció se n'escull una segons la plataforma i la capacitat (`shared::async_sc` / `shared::async_sc_bounded`); els punts finals bloquejants i els asíncrons segueixen la mateixa regla, i només la construcció mixta fixa el punt final bloquejant en la via asimètrica:

- Asimètrica: al camí calent, el productor només executa un `light_barrier`; si Linux ha registrat `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (o Windows), és un `compiler_fence`, és a dir, zero barreres de maquinari per missatge; el costat de parada paga un `heavy_barrier` a nivell de procés (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simètrica SC: ambdós extrems executen un `fence(SeqCst)` entre la publicació i la detecció, unes 7,5 ns per missatge, però la parada no requereix una actualització a nivell de procés.

L'esquema asimètric estalvia dues barreres per missatge; el cost només es fa palès quan realment s'apraca. Amb una taxa d'aparcament baixa, és més ràpid (scenaris de pas −25% −44%), però quan l'aparcament és intens, perd per un factor de 1,5–1,6 (forma ping-pong amb capacitat 1). Per tant, el valor per defecte per als terminals acotats és: `cap <= ASYNC_SC_MAX_BOUND` (256) va per SC, `cap > 256` i els terminals il·limitats van per l'esquema asimètric per defecte de la plataforma; `Multiplex` tria el costat per cada flux segons la seva pròpia capacitat. Els escenaris `chan/rt_*_park` porten files de comparació `_asym`, els escenaris `chan/rt_*_b100` porten files de comparació `_sc`, i `./tool/benchGuard.js` utilitza les seves ratios mitjanes per vetllar per ambdós extrems d'aquesta regla.

### Seleccion de ruta

`Select::new(mode)` crea un selector; `add` retorna `Result<usize, SelectError>` i, en cas d'èxit, inclou el número de ranura; `remove` cancel·la el registre, i `active_cnt` compta els canals registrats. Un mateix punt final de recepció només pot ocupar una ranura dins d'un selector; els punts finals de recepció d'un únic esperador (SPSC/MPSC) només es poden vincular a un selector alhora; infringir qualsevol d'aquestes restriccions retorna `SelectError::AlreadySelected` i manté intacta la vinculació anterior. Els punts finals de recepció de múltiples esperadors (MPMC) poden ser compartits per diversos selectors. Un selector pot registrar com a màxim `sel_state::SLOT_CAP` ranures; si se'n supera el límit, `add` retorna `SelectError::Full`; una crida `add` rebutjada no modifica el mapa de bits de disponibilitat, i el cost del registre no depèn del nombre de canals ja registrats.

L'espera bloquejant utilitza `try_select`, `select` i `select_timeout`; l'espera asíncrona utilitza `select_async` i `select_with_timer`, i `select_timeout_async` reutilitza la roda de temporització sota `rt`. `Rr`, `Rand` i `Bias` de `SelectMode` determinen l'ordre d'escaneig quan diversos canals estan llestos alhora.

`SelectToken::slot_idx` llegeix el número de ranura; `recv` extreu el missatge del destinatari corresponent; si el token es destrueix sense consumir, s'alliberarà la ranura reservada.

`state` retorna `sel_state::SelState`, compartit pel selector i els diferents canals; altres fils el poden utilitzar per observar l'estat d'espera (`is_waiting_sc`), ja que el selector en si mateix no es comparteix entre fils.

Quan diversos receptors són del mateix tipus, es pot utilitzar `TypedSelect`: fixa el tipus de receptor en la signatura i, en temps d'execució, actua com un `Select` amb `SelectMode::Rr`; les ranures, el mapa de bits, l'escaneig del mateix tipus i el protocol de despertada són exactament els mateixos; el paràmetre de tipus només serveix per rebutjar en temps de compilació receptors de tipus diferent. La interfície és idèntica a la de `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; amb `rt` també hi ha `select_timeout_async`. `TypedToken::slot_idx` proporciona la ranura, i `recv(&R)` n'extreu el missatge.

La demostració següent correspon a `examples/typed_select.rs`:

```rust
//! Exemple d'ús de `TypedSelect`, amb un tipus fixat, en canals de la mateixa classe.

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

`Multiplex::new()` crea un multiplexor homogeni de múltiples corrents; `bounded_tx` i `bounded_tx_with_weight` connecten els emissors i retornen `MTx`. L'esbuig bloquejant utilitza `try_recv`, `recv` i `recv_timeout`; l'esbuig asíncron utilitza `recv_async` i `recv_with_timer`, i `recv_timeout_async` reutilitza la roda de temporització sota `rt`. Cada canal esbuja com a màxim el pes de missatges per cicle; `DEFAULT_WEIGHT` és 128.

### Canals d'un sol ús

`oneshot::channel()` retorna `(OneshotTx, OneshotRx)`. El remitent només pot cridar `send(self, val)` una vegada; el receptor llegeix bloquejant mitjançant `try_recv`, `recv` o `recv_timeout`, o bé pot actuar directament com un `Future` o cridar `recv_with_timer` per esperar de manera asíncrona; amb `rt` activat, també ofereix `recv_timeout_async` i `bind_ui_wake`.

`OneshotPool::new(cap)` cacheja com a màxim `cap` nuclis; `channel()` n'agafa un i el retorna en acabar; les peticions posteriors reutilitzen preferentment els nuclis en memòria cau.

### Difusió de tancament

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()` i `mpmc::null_async()` retornen un `CloseHandle` i el destinatari.

`CloseHandle` es pot clonar; `tx_cnt` retorna el nombre de manetes restants, i `close` consumeix explícitament la maneta actual; `is_closed` de la maneta d'enviament indica si tots els punts finals de recepció ja s'han tancat. Quan s'allibera l'última maneta, `recv` del punt final de recepció retorna un error de tancament.

### Grups d'espera

`WaitGroup::new`, `with_data` i `with_threshold` creen grups d'espera; `guard` genera un `WaitGuard`, que decrementa el recompte en el seu desconstructor; `set_threshold` ajusta dinàmicament el llindar de despertada; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` i `wait_async` consulten i esperen; amb `rt` activat, també hi ha `bind_ui_wake`.

`InlineWaitGroup` defineix el llindar com a genèric de constant i ofereix `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait` i `wait_timeout`; pot incrustar-se dins d'una estructura.

### Mesura de memòria

`examples/mem_audit.rs` instal·la un distribuïdor de memòria amb comptador i imprimeix tres esdeveniments precisos d'assignació de pila per a cada tipus de canal: després de la construcció, després d'enviar un sol missatge i els blocs de reserva que encara es mantenen després de l'esbuig.

```sh
cargo run -p hio_chan --example mem_audit
```

La part en línia s'imprimeix separadament amb `size_of`. Els bucles delimitats i els blocs de missatges són principalment a la pila; les màsimes i les matrius de carrils de separació són principalment en línia.

### Operacions i errors unificats

`BlockTx`, `BlockRx`, `AsyncTxOp` i `AsyncRxOp` permeten que el codi genèric tracti uniformament els extrems del mateix tipus.

Els errors es distingeixen per operació: `TrySendErr` té `Full` i `Closed`; `SendErr` indica que tots els destinataris s'han tancat; `SendTimeoutErr` té `Timeout` i `Closed`; `TryRecvErr` té `Empty` i `Closed`; `RecvErr` indica que tots els emissors s'han tancat; `RecvTimeoutErr` té `Timeout` i `Closed`. Qualsevol error d'enviament fallit permet recuperar el missatge mitjançant `into_inner`.

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
