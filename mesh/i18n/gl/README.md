# hio_mesh

A capa de comunicación entre cores do tempo de execución de hio, dirixida a arquitecturas multi-core de memoria compartida e tempos de execución con fíos ligados. Para cada par de cores mantén un canle dirixido de un produtor e un consumidor, para cada core mantén unha caixa de entrada na que produtores externos poden escribir en concurriencia, e coordina a despertada entre cores mediante a beira de dormido.

Por riba dos canles e da caixa de entrada ofrécense tres subsistemas: `SockDispatcher` distribúe entre os núcleos, segundo a carga, os sockets non vinculados recibidos no lado de escucha; `SpawnHub` crea unha caixa de entrada por núcleo e divídena en worker e client, mentres que `SpawnClient::spawn_on` envía un future `!Send` ao núcleo especificado para a súa execución; `Sharded<T>` mantén unha instancia de servizo `!Send` para cada núcleo nun fío dedicado e proporciona puntos de entrada para chamadas entre núcleos. `Sharded` utiliza directamente o `SpawnInbox` e o `WakeSlot` internos de cada partición, sen pasar por `SpawnHub` nin `WakeMatrix`. Estas rutas só transfiren a propiedade, sen compartir o estado das tarefas.

## Características principais

- Matriz SPSC direccional con asignación perezosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` só asigna `core_cnt²` cabeceiras `CachePad<LazySpscRing<T>>`; os arrays de slots só se asignan no primeiro escrito. Os pares direccionalmente sen tráfico e as diagonais sen usar non ocupan memoria de slots. `CachePad` alíñase a 128 bytes en x86_64 e aarch64, de forma que os pares direccionalmente adxacentes non se disputan liñas de caché. A matriz é `!Sync`; `split` separa un único `CoreEndpoint` por núcleo. Os endpoints son `Send` pero `!Sync`, o que garante que cada aro ten un só fío de produtor e un só fío de consumidor.
- Caixa de entrada MPSC segmentada sen envoltorio: `MpscInbox<T>` almacena os valores directamente mediante `hio_queue::MpscSeg<T>`. Antes da primeira inserción non se asigna memoria; cun fluxo estable, reutilízase en bloques de 64 prazas e consérvanse dous bloques de reserva, sen volver envolver cada mensaxe. Para inserir, primeiro execútase `pending_cnt.fetch_add(1, Release)` e despois escríbese o valor; a recompoboación no limiar de espera evita omitir elementos que se están a publicar. `try_pop` executa `fetch_sub(1, Release)` tras extraer un elemento; ao atopar un elemento reservado pero aínda non publicado, retrásese en vez de xirar en baleiro, e `trim_spare` permite devolver os bloques de reserva. Os manexadores de produtor `MpscPush<'_, T>` e `InboxTx<T>` implementan `Sync` para admitir a escritura compartida por varios produtores; `InboxRx<T>` e `MpscInbox` ofrecen `recv_async` e `drain_async` sen sondeo grazas a `InboxWaker`, un espazo de activación sen bloqueo dun só byte.
- Despertada pola beira de dormido: `CoreWakeGate<R>` coordina os dous lados mediante catro estados: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; a máquina de estados reutiliza `hio_queue::SleepGate`, pechando a mesma beira de Dekker que o executor e demais compoñentes de hio. O produtor publica primeiro a mensaxe, executa `light_barrier` e despois lée o estado; só a beira estreita `CORE_SLEEPING -> CORE_PENDING` chama a `RemoteWake` para entrar no kernel, e só tras o aceito do backend se pon `CORE_NOTIFIED`. Un produtor que atopa `CORE_PENDING` agarda a que esa recollida se asente, sen tratar unha recollida non entregada como notificada; se a despertada falla, a beira revólve a `CORE_SLEEPING` e o seguinte produtor (ou o chamador ao reintentar) reinicia a despertada. O consumidor en `prepare_sleep` entra primeiro no estado de dormido (esta operación inclúe a refresca de escribas de buffer de todo o proceso), despois revisa a cola, e só se permite suspendese se realmente non hai traballo; ao volver da suspensión chámase a `finish_sleep`. `WakeMatrix<R>` garda por core unha porta aliñada a liña de caché independente, que pode crearse de forma autónoma con `new` ou compartir o `CoreState` do executor mediante `new_with_state`.
- Execución remota de futures `!Send`: as restricións de `SpawnClient::spawn_on` son `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`; tanto o contorno do clausura como a saída deben cruzar fíos. O future construído polo clausura no núcleo de destino pode ser `!Send` e conservar `Rc`, `Cell` ou `RefCell`. Cando o fío do núcleo de destino entra en `CoreContext`, executa o clausura e programa o future mediante `try_spawn_local`; os panic captúranse e convértense en `MeshError::TaskPanicked`. O resultado devólvese a través de `RemoteJoinHandle<T>`, un canal sen bloqueo dun só valor baseado en `hio_queue::Oneshot`; cando o núcleo de destino publica o resultado non aplica ningún bloqueo, polo que se pode agardar desde o núcleo orixinal, un terceiro núcleo ou un executor externo. Descartar o manexador só cancela a espera, non a tarefa. Como a tarefa insérase na cola antes de activarse, `spawn_on` devolve `(RemoteJoinHandle<T>, Result<()>)`: o nivel exterior indica unicamente que aínda non se inseriu, e o interior informa do resultado da activación da tarefa xa inserida. Se a activación falla, devólvese `MeshError::WakeFailed`; a tarefa permanece na caixa de entrada, o manexador segue sendo válido, e o chamador pode reintentar a activación con `SpawnClient::notify` e, a continuación, agardar normalmente polo manexador para obter o resultado, sen necesidade de volver envialo nin con risco de perdelo.
- Contedor particionado simétrico: `Sharded<T>` constrúe unha instancia de servizo `!Send` para cada núcleo nun fío dedicado. `invoke_on` / `invoke_on_all` / `map_reduce` realizan chamadas entre núcleos e agregan os resultados; `stop` baleira primeiro as tarefas e despois recolle as instancias unha a unha. `invoke_on` envía unha única activación: cando a tarefa escribe no `SpawnInbox` da súa partición, o activador raíz da partición marca simultaneamente o Future de destino e activa o bucle. O bucle da partición e a sinalización de parada comparten o mesmo `WakeSlot` interno sen bloqueo; ao substituír un activador antigo, este engádese só á lista de retiro e libérase cando se destrúe o espazo. A inicialización dispón de tres niveis: `start_with` arrinca cun parámetro unitario, `start_with_arg` recibe un parámetro por núcleo, `start_with_enter` instala, unha vez establecido o controlador, un gardián de entrada que permanece activo durante toda a vida do fío de traballo e cubre `init` e todas as chamadas; `start_with_enter_tick` fai que o executor da partición emprega a mesma escala temporal que o chamador. `core_cnt`, `stop` e `stop_blocking` consultan, respectivamente, o número de particións e permiten pechar de forma asíncrona ou sincrónica.
- Dispersión de sockets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa o número de núcleos, a capacidade do anel, a matriz de activación e a política de selección; `split` proporciona a cada núcleo un `SockCorePort`, un `Arc<CoreLoadTable>` compartido e un `Arc<WakeMatrix<R>>`. `CoreLoadTable` contén, para cada núcleo, un `AtomicU32` aliñado a unha liña de caché; `SelectPolicy::PowerOfTwo` realiza só dúas lecturas relaxadas e selecciona o destino en tempo constante, `RoundRobin` emprega un cursor privado por porta e `LeastLoaded` realiza un escaneo lineal; a fonte aleatoria é `fastrand::Rng` e a semente proporciónaa o chamador. En cada dispersión, `OwnedConnGuard::acquire` reserva primeiro a praza de carga do destino; se o anel está cheo, a operación se cancela ou se pecha, a reversión prodúcese automaticamente coa destrución do sobre. O núcleo destinatario obtén un `AdoptedSock<S>` mediante `try_recv_from` ou `drain_inbox`; mentres o socket permaneza vivo, mantense a contaxe de carga, e cando o gardián se libera, a contaxe dese núcleo dimínúe en un, reducindo a cero se non hai outras conexións. `dispatch_to` entrega directamente ao núcleo especificado, `try_recv_envelope_from` recupera un `SockEnvelope<S>` acompañado dun gardián; `new_from_remote_li` crea directamente o distribuidor empregando os identificadores de activación de cada núcleo, e `load_table` / `wake_gate` / `has_pending` permiten que os fíos de traballo consulten o estado.

## Disposición de ficheiros

- `src/lib.rs`: declaracións de módulos, reexportacións na raíz do crate, documentación a nivel de crate e restricións globais de lint.
- `src/error.rs`: as ramas de fallo de `MeshError` e o sinónimo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e o endpoint de cada núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e a manxa do produtor `MpscPush`.
- `src/wake.rs`: a beira de catro estados de `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` e `RemoteJoinHandle` baseado en `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` é un contedor de fragmentación simétrica que inclúe, para cada fragmento, a súa caixa de entrada, a praza de activación, o acordo de inicio, o sinal de parada e o ciclo de vida dos fíos de traballo; o límite inferior da pila dos fíos de traballo coincide co do tempo de execución.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostración completa de execución remota de futuros `!Send` e despache de soquetes por núcleo.

## Uso e interface

O seguinte exemplo completo e executábel corresponde a `examples/spawn_dispatch.rs`:

```rust
//! Executa un future `!Send` no core de traballo e distribúe soquetes entre os cores da mesh.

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

/// Recibe o core de traballo xerado a distncia.
const SPAWN_CORE: usize = 0;

/// Número de soquetes entregados ao distribuidor.
const CONN_CNT: usize = 16;

/// Número de cores cubertos polo distribuidor.
const CORE_CNT: usize = 3;

/// Capacidade do anel: cada soquete distribuído cabe, sen volta por cola chea.
const RING_CAP: usize = CONN_CNT;

/// Orzamento de traballos e tarefas que o fío de traballo procesa por rolda.
const BUDGET: usize = 32;

/// Soquete lineal simulado: non é `Copy`, polo que ao distribuírse move como un descriptor real.
struct MockUnboundSock {
  /// Identificador único que sustitúe o descriptor de ficheiro.
  fd_id: usize,
}

/// Enderezo de contraparte determinista derivado do identificador do soquete.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Manexo de despertada sostido por un canle sen limites.
///
/// Unha despertada emitida entre a revisión do dormido e a suspensión queda na cola, polo que
/// o fío de traballo non se bloquea nunha notificación xa producida.
#[derive(Clone)]
struct ParkWake {
  /// Despierta o fío de traballo suspendido.
  tx: Sender<()>,
}

impl ParkWake {
  /// Crea o extremo receptor mantido polo fío de traballo e o manexo correspondente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Crea un manexo para un core que nunca se suspende.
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

/// Despertador de tarefas locais que levanta a suspensión do fío agardente.
struct ThreadWake {
  /// Fío bloqueado en `block_on`.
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

/// Impulsa `fut` no fío chamador ata a súa completude.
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

/// Baleira os traballos xerados e as tarefas locais dun só core ata que `stop` se pon.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` primeiro executa os traballos en cola, despois, baixo a barreira completa da porta de dormido,
    // revisa a caixa de entrada e a cola local, e só entón permite a suspensión.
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

/// Executa un future `!Send` en `SPAWN_CORE` e agarda o resultado.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // O informe de resultados interno comunica o resultado da activación das tarefas xa encoladas; mesmo que sexa necesario reintentar a activación, o identificador segue sendo válido.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dúas variables locais `Rc<Cell>` fan que este future sexa `!Send`; ambas só
      // se crean e usan no core de traballo, nunca no fío chamador.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Libera o fío de traballo suspendido para que o seu bucle observe a bandexa de parada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribúe soquetes simulados por selección azarosa de dous e comprobando a liberación da carga.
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

  // O core 0 actúa como receptor: cada soquete é elixido pola estratexia de azar de dous
  // e móvese polo anel dirixido do core obxectivo.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada porto baleira os soquetes dirixidos ao seu core.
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

  // Descartar os soquetes aceptados solta todas as gardas e pón a táboa de carga a cero.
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

## Contexto do deseño

A comunicación entre cores ten dúas aproximacións comúns: compartir unha cola global ou establecer un canle independente para cada par de cores. A cola global require sincronización global, e a contenda escala co número de cores; os canles independentes limitan a contenda a un par de cores, pero a memoria de slots de `core_cnt²` anéis pode superar moi amplamente o volume de comunicación real. `hio_mesh` conserva a natureza sen bloqueos dos canles independentes, e adia a asignación de slots ata o primeiro escrito: o custo fixo son só `core_cnt²` cabezas de anel e `core_cnt` portas de despertada; o custo real crece coas parellas dirixidas activas. Un par de cores inactivo nin asigna slots nin xera contenda de liñas de caché.

O deseño da beira de dormido ataca a asimetría de custos entre os dous lados. O produtor executa por mensaxe só unha `light_barrier` e unha lectura de estado; se o obxectivo está en `CORE_RUNNING` ou `CORE_NOTIFIED` non se dispara ningunha chamada de sistema. O consumidor executa por suspensión só unha `heavy_barrier`, e a revisión da cola tras entrar no estado de dormido tapa a xanela de perda de despertada. Só o produtor que recolle de `CORE_SLEEPING` a `CORE_PENDING` chama á despertada de fondo; só tras o aceito do backend publícase `CORE_NOTIFIED`; en caso de fallo revólve a `CORE_SLEEPING` e a notificación do seguinte produtor reinicia a despertada. Un produtor que atopa unha recollida en tránsito en `CORE_PENDING` agarda a que se asente antes de decidir, polo que non hai unha beira de «recollido pero nunca entregado» que se trate como notificado. As portas ocúpan liñas de caché independentes por core, e a notificación dun produtor non invalida o estado de dormido dun core veciño.

A colocación de soquetes emprega selección aleatoria de segunda orde: cada vez só se leen os contadores relaxados de dous núcleos e escóllese o máis lixeiro, sen necesidade de candado global nin de instantánea atómica de todos os núcleos. Os contadores de `CoreLoadTable` son independentes cada un; o resultado da selección é só unha pista de colocación e non un punto de sincronización. A corrixidese verdadeira garantíse por `OwnedConnGuard`, e o aro cheo, a cancelación e o peche revogan exactamente unha ocupación ao destruírse o envoltorio. O estado do selector permanece no núcleo do porto; `PowerOfTwo` e `RoundRobin` son en tempo constante, e `LeastLoaded` é un escaneo lineal.
