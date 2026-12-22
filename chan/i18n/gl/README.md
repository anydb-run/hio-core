# hio_chan

Biblioteca de canles de hio: o mesmo núcleo de colas sen bloqueos ofrece simultaneamente endapontos bloqueantes e endapontos asíncronos.

A especie estática determínase na creación da canle; os endapontos poden reorientarse sen copia. Os nós de espera de suspensión e activación fíxanse en futuros ou en marcos de pila do chamador; o envío e a recepción habituais non asignan memoria do apilón.

## Probas de rendemento

${ ./bench.md }

## Características principais

- Nós de espera fixos na pila: `SingleWait` inlínanse no núcleo da canle, `WaitNode` actúa directamente como campo de `RecvFut` e `SendFut`, a suspensión asíncrona e a suspensión bloqueante comparten o mesmo conxunto de máquinas de estados, e o camiño de espera non empaxela.
- Especies estáticas: `spsc`, `mpsc`, `mpmc` elixen en tempo de compilación a implementación da cola, a cardinalidade de produción e consumición e o rexistro de espera; `Single` e `Multi` indican se o manipulador pode clonarse e compartirse entre liñas de execución.
- Interoperabilidade entre endapontos bloqueantes e asíncronos: catro combinacións de construción cubren envío e recepción bloqueantes, asíncronos e mixtos; `into_async` e `into_blocking` transfiren directamente a posesión do núcleo sen copiar datos.
- Canle dunha soa lectura-escritura atómica: `oneshot` emprega as bandeiñas de saída do emisor e do receptor para determinar a posesión do núcleo; unha rolda completada non require operacións atómicas no receptor; `OneshotPool` reutiliza núcleos para evitar asignacións repetidas.
- Difusión de peche: `NullQueue` non transporta mensaxes, só difunde que todos os emisores pecharon; `CloseHandle` é clonable, e actívase o receptor cando se libera o último manipulador ou cando se chama explicitamente a `close`.
- Grupos de espera compactos: `WaitGroup` empaqueta os bits de espera, a cantidade de gardas e a contaxe de propietarios nun único valor atómico de 64 bits; `guard` e a destrución do garda executan unha soa actualización atómica cada un; `InlineWaitGroup` pode incrustarse directamente.
- Primitivas de roteo: `Select` rexistra ata 64 eventos de chegada de canles cun mapa de bits; ao superalo, engádanse palabras de desbordamento baixo demanda, e admítense esperas bloqueantes e asíncronas; cando os slots activos son homogéneos, o varrido completo dun turno efectúase dentro dunha función de estado único. `TypedSelect` fixa o tipo do receptor na sinatura; en tempo de execución segue o mesmo roteo por rotación de `Select`, e os parámetros de tipo só se usan para rechazar en compilación receptores heteroxéneos; `Multiplex` esgota as canles isomorfas segundo o peso por canle.
- Canles de mesma liña de execución: `*_local_async` devolve endapontos `!Send`; o compilador garante que ambos os extremos queden na mesma liña de execución, polo que o núcleo desactiva todas as cercas de activación inter-núcleo.
- Seleccione o protocolo de activación segundo a plataforma e a capacidade: ao construír endpoints entre fíos, o protocolo determínase segundo `barrier::light_barrier_free()` e a capacidade. Linux rexistra a aceleración `membarrier`; en Windows, os endpoints de gran capacidade e sen límite seguen o protocolo asimétrico de «cero barreiras de hardware en ruta quente + unha actualización a nivel de proceso no lado de repouso». Para capacidades pequenas (`cap <= ASYNC_SC_MAX_BOUND`, 256) e as demais plataformas mantense o SC simétrico; véxase `shared::async_sc_bounded`.
- Integración opcional en tempo de execución: ao activar `rt`, a activación intra-núcleo encolónase en LIFO sen operacións atómicas, a temporización reutiliza a roda de temporización de 4 KB, e un gabo a 1 Hz recupera os bloques libres das colas segmentadas.

## Control por características

- Compilación por defecto (sen características): canles, endpoints bloqueantes e asíncronos, selección de rutas, grupos de espera, canles dunha soa vez e difusión de peche
- `rt` (non por defecto): incorpora [hio_exec](https://docs.rs/hio_exec); engade `send_timeout` e `recv_timeout` aos endpoints asíncronos, así como `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` e a porta de activación da UI
- `spin-stats` (non por defecto): contadores locais por fío para o selector (`spin_stat::Stats`, `take` e `record_*`) e reenvío de `hio_queue/spin-stats`; o selector rexistra por fío o número de sondaxes de ranuras; cando está desactivado por defecto, o custo de contaxe é cero

O módulo `rt` é `pub(crate)` por si mesmo e non se expón externamente; unha vez activado, só se exporta `TrimSpare` a través da raíz do crate, e o portón de despertar da UI exportase a través do módulo `ui_wake` e de `ChanUiGate`.

Os endapontos asíncronos non dependen de `rt`: `send` e `recv` xeran futuros sen empaxelar; `send_with_timer` e `recv_with_timer` aceptan calquera futuro con temporizador.

## Disposición de ficheiros

- `src/lib.rs`: declaracións de módulos, reexportación de tipos de endapontos e erros, e traits unificados `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipos de erro para operacións de canle e temporizacións.
- `src/block_tx.rs`: emisores bloqueantes `Tx`, `MTx` e `WeakTx`.
- `src/block_rx.rs`: receptores bloqueantes `Rx`, `MRx`, `WeakRx` e vistas de iterador.
- `src/async_tx.rs`: emisores asíncronos `AsyncTx`, `MAsyncTx` e futuro de envío sen empaxelar `SendFut`.
- `src/async_rx.rs`: receptores asíncronos `AsyncRx`, `MAsyncRx` e futuro de recepción sen empaxelar `RecvFut`.
- `src/local.rs`: endapontos de mesma liña `LocalTx`, `LocalRx` e futuros `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: construtores de un produtor e un consumidor, e alias de especie `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: construtor para múltiples produtores e un único consumidor, así como alias dos tipos `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/mpmc.rs`: construtor para múltiples produtores e múltiples consumidores, así como alias dos tipos `Ring`, `One`, `Seg`, `SegFifo` e `Null`.
- `src/flavor.rs`: definicións de especies estáticas `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: núcleo `ChanShared` que illa a cola e a contaxe de referencia en frío nunha liña de caché de 128 bytes.
- `src/wait/`: rexistro de espera `WaitReg`, nodo de bloque `BlockNode`, nodo asíncrono fixable nun futuro `WaitNode` e `SingleWait` integrado.
- `src/wait_multi.rs`: rexistro de múltiples agardadores `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` e `SelectRx`, inclúe a entrada asíncrona e a implementación de slot.
- `src/typed.rs`: casca de tipo homogéneo de `Select`, `TypedSelect` e `TypedToken`, que fixa o receptor en compilación mediante parámetros de tipo.
- `src/sel_state.rs`: mapa de bits de chegada sen bloqueos e estado de espera compartidos por `Select` e `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` e `DEFAULT_WEIGHT` con baleirado por lotes ponderados.
- `src/oneshot.rs`: canles dun só uso `OneshotTx`, `OneshotRx` e pozo de núcleos `OneshotPool`.
- `src/null.rs`: cola de difusión de peche sen buffer `NullQueue` e `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` e `WaitGuard`.
- `src/stream.rs`: axuíllas de carreira con temporización e estados de sondeo reutilizables de `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: módulo privado baixo a característica `rt`, que proporciona `TrimSpare` e ganchos de recollida de blocos libres; só se exporta `TrimSpare` a través da raíz do crate.
- `src/ui_wake.rs`: `ChanUiGate`, a porta de activación unilateral desde a UI baixo a característica `rt`, reutiliza o `SleepGate` de [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: módulo de contaxe local por fío para o selector baixo a característica `spin-stats` (`Stats`, `take` e `record_*`).
- `examples/basic.rs`: demostración completa de conmutación bloqueante e conversión de bloqueante a asíncrono.
- `examples/typed_select.rs`: demostración de conmutación bloqueante de `TypedSelect` para canles homoxéneas.
- `examples/mem_audit.rs`: contabiliza a memoria permanente de canles libres e informa de eventos de asignación en tres categorías: construción, envío único e despois de baleirar.

## Uso e interface

O seguinte exemplo completo corresponde a `examples/basic.rs`:

```rust
//! Amosa hio_chan con mestura bloqueante e asíncrona, conmutación de Select e temporizacións de rt.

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
  // 1. MPSC bloqueante e Select de multicanle entre liñas de execución do sistema operativo.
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

  // 2. Produtor bloqueante -> receptor asíncrono de hio_exec, con temporización de roda de 4 KB.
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

A saída da demostración ten dúas liñas: `blocking select received: ["alpha", "beta"]` (a orde depende da sucesión dos dous fios de execución dos produtores) e `hybrid async value: 42`. O segundo segmento require activar a característica `rt`.

### Construtores

`hio_chan::spsc`, `mpsc`, `mpmc` exportan cada un as seguintes funcións:

- `bounded_block(cap)`: anel limitado, con emisor e receptor bloqueantes.
- `bounded_async(cap)`: anel limitado, con emisor e receptor asíncronos.
- `bounded_block_async(cap)`: anel limitado, con emisor bloqueante e receptor asíncrono.
- `bounded_async_block(cap)`: anel limitado, con emisor asíncrono e receptor bloqueante.
- `one_block()`, `one_async()`: cola de relevo de capacidade 1.
- `unbounded_block()`, `unbounded_async()`: cola segmentada sen límite.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: variación FIFO global da cola segmentada sen límite (`SegFifo`), que garante a orde de recepción entre todos os produtores e tras o movemento de manipuladores entre liñas, baseándose en números de billete; o custo é que varios produtores comparten unha única liña de caché de billete. `mpmc` e `mpsc` inclúen ambas.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canles de mesma liña de `spsc` e `mpsc`, que devolven `LocalTx` e `LocalRx`.
- `mpsc` e `mpmc` teñen tamén `null_block()`, `null_async()`: canles de difusión de peche que devolven `CloseHandle` e o receptor.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` e `new::<F, S, R>()`: constrúen extremos a partir dun `Flavor` personalizado; `build_sc` impoñe o protocolo de despertar en ambos extremos.

Os construtores devolven alias para pares de extremos: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` e `AsyncBlockPair<F>`; `spsc` e `mpsc` teñen ademais `LocalPair<F>` do mesmo fío.

O `Seg` de `mpsc::unbounded_block()`, `mpsc::unbounded_async()` e `mpsc::unbounded_local_async()` é unha cola sen límite separada por liña do produtor: dentro da mesma liña de execución do produtor, os envíos son estritamente FIFO; entre distintos produtores non hai garantía de orde. A separación basease na liña de execución e non no manipulador de envío, polo que se move un manipulador `MTx`, `MAsyncTx` a outra liña, as súas propias mensaxes anteriores poderían chegar despois das enviadas pola nova liña. Para manter a orde dun solo manipulador tras o movemento entre liñas, fágase que ese manipulador se fixe nunha única liña para enviar, ou síncronícese o envío manualmente.

Cando se requira orde global, use en vez `mpsc::unbounded_block_fifo()` ou `mpsc::unbounded_async_fifo()` (`SegFifo`): mantén unha cadea de billete único, o receptor ve as mensaxes de todos os produtores na orde de envío, e o movemento de manipuladores entre liñas non altera a orde; o custo é que cada mensaxe de varios produtores contende pola mesma liña de caché de billete, e o throughput diminúe co número de produtores. Priorícese o throughput e dependa só da orde dentro dunha soa liña cando use o `Seg` predeterminado.

O `Seg` de `mpmc::unbounded_block()`, `mpmc::unbounded_async()` tamén se separa por liña do produtor: 16 carrís independentes de `MpmcSeg` xestionan cada un varios produtores e varios consumidores; os consumidores barren rotativamente entre carrís. FIFO dentro da mesma liña do produtor, sen orde entre distintos produtores; o efecto do movemento de manipuladores entre liñas é o mesmo que en `mpsc`. Cando se precise orde interliña dun solo manipulador ou orde global de billete, use `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), que volta a unha cadea única de `tail`/`head`, cun custo de que todas as liñas contenden pola mesma liña de billete.

As 16 carrís dos `Seg` predeterminados instálanse ao xeito, cada un só cachea 1 / 2 bloques de reserva; a memoria permanente dunha canle baleira é arredor de 1,2 KB (MPSC) e 0,9 KB (MPMC); un carril único de `SegFifo` arredor de 2,0 KB e 1,4 KB (carga `u64`). Os carrís non utilizados non asignan bloques de mensaxe; cada carril de produtor só instala a capa exterior e asigna o primeiro bloque no primeiro envío (coa carga `u64`, a capa exterior é de 512 bytes, o bloque de 2072 / 1024 bytes); o consumidor barre segundo o mapa de bits `used`, un produtor nun carril de número alto só se sonda unha vez. Cando hai moitas canles e poucos fios de envío, prefirese `Ring` ou `SegFifo`.

### Endapontos bloqueantes

`Tx` e `MTx` proporcionan `try_send`, `send`, `send_timeout`, `send_batch` e `send_batch_vec`; `Rx` e `MRx` proporcionan `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` e `iter`.

Ambos os extremos teñen consulta de estado con `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` converte a endapunto asíncrono. O `downgrade` de `MTx`, `MRx` produce `WeakTx`, `WeakRx`; os manipuladores fracos non alían a vida útil da canle.

### Endapontos asíncronos

`AsyncTx`, `MAsyncTx`, `AsyncRx` e `MAsyncRx` proporcionan `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, así como `send_with_timer` e `recv_with_timer`. Con `rt` activado, ademais de `send_timeout`, `recv_timeout`, `bind_ui_wake` e `register_reclaim`. O `downgrade` de `MAsyncTx` e `MAsyncRx` dá `WeakAsyncTx` e `WeakAsyncRx`; as manetas débiles non prolongan a vida do canal.

`AsyncTx` e `AsyncRx` usan un rexistro dunha única ranura de espera; `send`, `recv` e as súas variantes temporizadas empristan de forma exclusiva `&mut self`, polo que nun mesmo punto final só pode haber un future pendente; `MAsyncTx` e `MAsyncRx` usan un rexistro de múltiples agardantes e seguen usando `&self`, polo que poden agardar en paralelo.

`AsyncStream` e `AsyncSink` empristan de forma exclusiva, respectivamente, `AsyncRx` e `AsyncTx` durante a construción (`new(&mut rx)` e `new(&mut tx)`), gardando o estado dos futures entre consultas para que o bucle select poida consultar repetidamente a recepción e o envío.

### Canles de mesma liña de execución

Cando ambos os extremos se usan na mesma liña de execución, as cercas do protocolo de activación só son un custo. Construtores como `spsc::bounded_local_async`, `mpsc::bounded_local_async` devolven `LocalTx`, `LocalRx`; o seu `PhantomData<Rc<()>>` fai que os endapontos e os futuros xerados por `send`, `recv` sexan `!Send`, o compilador rexeita o movemento entre liñas, e o núcleo omite `sc_fence`, `light_barrier` e as cercas do bordo parado.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Dentro da mesma liña pódese enviar e recibir sen bloquear; alternando, nunca se suspende.
tx.try_send(1).expect("hai espazo");
assert_eq!(rx.try_recv().expect("en cola"), 1);

// Cando o anel está cheo, o futuro de send rexistra unha activación e agarda a que o extremo oposto na mesma liña saque elementos da cola.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ofrece `try_send`, `send`, `try_send_batch` e consulta de estado; `LocalRx` ofrece `try_recv`, `recv`, `try_recv_batch` e consulta de estado. O `LocalTx` de `mpsc` pódese clonar dentro da mesma liña; o de `spsc` non é clonable.

Os endapontos de mesma liña non ofrecen envío e recepción bloqueantes, `into_blocking`, manipuladores fracos, rexistro en `Select` nin `register_reclaim`: eses interfaces pasarían o núcleo a outra liña ou introducirían fronteiras interliñas, en conflito coa premisa de cercas evitadas.

### Protocolo de activación

Os puntos finais entre fíos teñen dúas rutas de peche con arestas de Dekker; durante a construción escóllese unha segundo a plataforma e a capacidade (`shared::async_sc` / `shared::async_sc_bounded`); os puntos finais bloqueantes e asíncronos seguen a mesma regra, e só a construción mixta fixa o punto final bloqueante na variante asimétrica:

- Asimétrico: no camiño quente, o produtor só executa `light_barrier`; en Linux cando se rexistra `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ou en Windows) é unha `compiler_fence`, é dicir, cero cercas hardware por mensaxe; o lado parado paga un `heavy_barrier` de nivel de proceso (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simétrico SC: cada extremo executa unha `fence(SeqCst)` entre a publicación e a sonda, arredor de 7,5 ns por mensaxe, pero o estacionamento non require refresco de nivel de proceso.

O esquema asimétrico aforra dúas barreiras por mensaxe; o custo só se paga cando de verdade se detén. Cunha taxa baixa de detención é máis rápido (escenarios de caudal −25 % −44 %), pero cunha detención densa perde 1,5–1,6 veces (forma de ping-pong con capacidade 1). Polo tanto, o valor predeterminado dos endpoints acoutados é: `cap <= ASYNC_SC_MAX_BOUND` (256) usa SC; `cap > 256` e os endpoints sen límite usan o protocolo asimétrico predeterminado da plataforma; `Multiplex` escolla o lado segundo a súa propia capacidade en cada fluxo. Os escenarios `chan/rt_*_park` inclúen liñas de contraste `_asym`, os escenarios `chan/rt_*_b100` inclúen liñas de contraste `_sc`, e `./tool/benchGuard.js` emprega as súas relacións mediana para defender os dous extremos desta regra.

### Conmutación

`Select::new(mode)` crea un selector; `add` devolve `Result<usize, SelectError>` e, en caso de éxito, inclúe o número da ranura; `remove` cancela o rexistro, mentres que `active_cnt` conta os canles rexistrados. Un mesmo punto final de recepción só pode ocupar unha ranura no selector, e un punto final de recepción dun único agardante (SPSC/MPSC) só pode estar vinculado a un selector á vez; incumprir calquera destas restricións devolve `SelectError::AlreadySelected`, mantendo intacta a vinculación previa. Os puntos finais de recepción de múltiples agardantes (MPMC) poden ser compartidos por varios selectores. O selector pode rexistrar como máximo `sel_state::SLOT_CAP` ranuras; se se supera ese límite, `add` devolve `SelectError::Full`. Unha chamada a `add` rexeitada non modifica o mapa de bits de canles listos, e o custo do rexistro non depende do número de canles xa rexistrados.

A espera bloqueante usa `try_select`, `select`, `select_timeout`; a espera asíncrona usa `select_async`, `select_with_timer`; `select_timeout_async` reutiliza a roda de temporización baixo `rt`. O `Rr`, `Rand`, `Bias` de `SelectMode` determinan a orde de barrido cando varias canles están listas á vez.

`SelectToken::slot_idx` le o número de fenda; `recv` extrae a mensaxe do receptor correspondente; se o token se destrúe sen consumirse, libérase a fenda reservada.

`state` devolve o `sel_state::SelState` compartido polo selector e os distintos canles; outros fíos poden usalo para observar o estado de espera (`is_waiting_sc`), xa que o selector en si non se comparte entre fíos.

Cando varios receptores son do mesmo tipo, pódese usar `TypedSelect`: fixa o tipo de receptor na sinatura e, en tempo de execución, é simplemente un `Select` que segue `SelectMode::Rr`; as ranuras, o mapa de bits, a escanea do mesmo tipo e o protocolo de activación son exactamente iguais. O parámetro de tipo só serve para rexeitar en tempo de compilación receptores de tipos distintos. A interface é idéntica á de `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer` e, con `rt`, tamén `select_timeout_async`. `TypedToken::slot_idx` indica a ranura e `recv(&R)` obtén a mensaxe.

A seguinte demostración corresponde a `examples/typed_select.rs`:

```rust
//! Demostración do uso de `TypedSelect` con tipos fixos en canles da mesma clase.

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

`Multiplex::new()` crea un multiplexor de fluxos homomorfos; `bounded_tx` e `bounded_tx_with_weight` enganchan o emisor e devolven `MTx`. O baleirado bloqueante usa `try_recv`, `recv`, `recv_timeout`; o baleirado asíncrono usa `recv_async`, `recv_with_timer`; `recv_timeout_async` reutiliza a roda de temporización baixo `rt`. Cada canle baleira un máximo de mensaxes igual ao seu peso por rolda; `DEFAULT_WEIGHT` é 128.

### Canles dun só uso

`oneshot::channel()` devolve `(OneshotTx, OneshotRx)`. O emisor só pode chamar unha vez a `send(self, val)`; o receptor pode ler bloqueando con `try_recv`, `recv` ou `recv_timeout`, ou ben actuar directamente como `Future` ou chamar a `recv_with_timer` para esperar de forma asíncrona. Cando `rt` está activado, tamén se ofrecen `recv_timeout_async` e `bind_ui_wake`.

`OneshotPool::new(cap)` garda en caché ata `cap` núcleos; `channel()` tira un e devólveo ao completarse; as seguintes peticións reutilizan preferentemente os núcleos en caché.

### Difusión de peche

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` devolven `CloseHandle` e o receptor.

`CloseHandle` pode clonarse; `tx_cnt` devolve o número de manexas restantes, mentres que `close` consome explicitamente a manexa actual; `is_closed` da manexa de envío indica se todos os puntos finais de recepción xa saíron. Cando se libera a última manexa, `recv` no punto final de recepción devolve un erro de peche.

### Grupos de espera

`WaitGroup::new`, `with_data` e `with_threshold` crean grupos de espera; `guard` deriva `WaitGuard` e reduce a contaxe ao destruír o gardián; `set_threshold` axusta dinamicamente o limiar de activación; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` e `wait_async` permiten consultar e esperar. Cando `rt` está activado, tamén se ofrece `bind_ui_wake`.

`InlineWaitGroup` dá o limiar como xenérico de constante e ofrece `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; pode incrustarse directamente nunha estrutura.

### Medida de memoria

`examples/mem_audit.rs` instala un asignador contador e imprime tres eventos precisos de asignación de apilón por tipo de canle: despois da construción, despois do envío dunha mensaxe, e os bloques de reserva que se seguran retendo tras baleirar.

```sh
cargo run -p hio_chan --example mem_audit
```

A parte enliñada imprímese separadamente mediante `size_of`. Os aneis limitados e os bloques de mensaxe son principalmente de apilón; os manipuladores e os arrays de carrís por liña son principalmente enliñados.

### Operacións e erros unificados

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permiten ao código xenérico tratar uniformemente endapontos do mesmo tipo.

Os erros distínguese por operación: `TrySendErr` ten `Full`, `Closed`; `SendErr` indica que todos os receptores pecharon; `SendTimeoutErr` ten `Timeout`, `Closed`; `TryRecvErr` ten `Empty`, `Closed`; `RecvErr` indica que todos os emisores pecharon; `RecvTimeoutErr` ten `Timeout`, `Closed`. Os erros de fallo de envío recuperan a mensaxe mediante `into_inner`.

## Detalles da avaliación de rendemento

${ ./bench/detail.md }
