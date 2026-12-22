# hio_exec

O núcleo de planificación de un só núcleo de hio. Un fío do sistema operativo ten en exclusividade un núcleo de execución; as tarefas, as colas preparadas, as rodas de tempo e as piscinas de bloqueo pertencen a ese fío. A ruta crítica de planificación non toma bloqueamentos nin emite instrucións atómicas.

Prové tres cousas ás capas superiores: crear e espertar tarefas, espertar tarefas segundo un límite de tempo e entregar chamadas de bloqueo a fíos fora do núcleo. Os eventos de remate entran polo controlador do chamante, polo que o mesmo núcleo pode funcionar sobre controladores de plataforma reais e tamén sobre un backend de probas determinista en memoria pura.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- Conteo de referencia con sesgo: a cabeceira de tarefa de 56 bytes usa un contaxe ordinario no fío propietario; só os espertadores clonados entre núcleos recorren o contaxe remoto, mentres que a espertada local, o clonado e a liberación son lecturas e escrituras comúns.
- Ranuras de tarefas en páxinas: cinco clases de tamaño, de 128 a 2048 bytes, rétanse en bloques de 16 KiB con aliñamento de 16 bytes; cada núcleo mantén unha caché de bloques libres. As rutas críticas de xeración e completado non emiten instrucións atómicas, e o enderezo mantense invariante durante a vida da tarefa. Cando todos os bloques dunha páxina enteira se devolven, a páxina pásase directamente ao alogador global. Unha clase de tamaño sen uso durante un pulso continuo de 1 Hz tamén bota os seus bloques en caché de volta á páxina, de modo que os núcleos ociosos non retexan memoria durante moito tempo. Unha future cuxa necesidade de aliñamento supere os 16 bytes recae nun aloamento de montón independente.
- Despertamento de raiz sen atómicas: o despertador da future raíz de `block_on` garda a contaxe de referencias e o bit de despertamento nunha cela ordinaria do fío propietario; o despertamento local, o clon e a liberación non emiten instrucións atómicas. Só os despertadores clonados a outro fío se promoven a referencia forte e notan o bucle por medio dunha campo atómica. O despertamento entre núcleos emítase a través dunha ranura de gancho sen bloqueamento; xa non se toma bloqueo por cada despertamento. Ao sinalar o peche, primeiro agárdase a que os sinais inter-nucleares en curso sexan dregados; despois, as referencias locais que quedaron convértense en contaxes de referencia forte, e os despertadores atrasados recóllesos o fío que sexa o último en liberar os.
- Bucle de entrada única: o executor fai só unha entrada de contexto por ronda; os billetes de despertamento, o avance do tempo e a activación de tarefas reutilizan o mesmo estado de entrada. Nuna ronda sen temporizadores, o reloio de recuperación amórcase a mostra cada 64 rondas; un bucle ocioso ou puramente local xa non chama ao reloio en cada ronda.
- Xiros adaptativos guiados polo despertamento remoto: só cando realmente se devolve un billete entre núcleos ou a future raíz observa un despertamento remoto é cando o presuposto de estadia se reimpón a `SHORT_SPIN_CNT`; cada xiro que non encontra traballo divídeo ao metade. Un bucle de I/O puramente de un só núcleo fai, polo tanto, cero xiros antes de entrar na espera do kernel, e diante dunha ráfaga do produtor remoto tamén captura o seguinte despertamento que lle segue.
- As tarefas non manteñen referencias: unha tarefa xerada a través dun contexto de núcleo só rexistra o número de contexto, o punteiro da caixa de entrada e a xeración, aforrando unha contaxe de referencia na xeración e outra na liberación. Os billetes inter-nucleares cain directamente na dita caixa de entrada, sen escanear o rexistro global. As caixas de entrada reutilízanse por xeración; os billetes caducados devólvense ao emisor, de modo que os despertadores atrasados non escriben nun contexto novo.
- Cola de listamento sen asignación: un aro fixo de 2 KB reside de forma permanente na caché L1; hai tamén un slot de espertada recente e unha lista encadeada intrusiva de desbordamento que reutiliza os campos da cabeceira da tarefa. Despois de que pase o pico, a cola volve á súa ocupación fixa.
- Temporización de tempo constante: a roda temporal de 4 niveis e 64 ranuras de mapa de bits ocupa un total de 4 KB; o seguinte prazo de caducidade calcúlase nunha soa operación mediante a rotación do mapa de bits e a contaxe dos ceros finais, omitindo por completo as ranuras baleiras; tamén se ofrece un `TimerSlot` independente que se pode reinstalar no mesmo lugar ou cancelar. `with_tick_ns` permite cambiar a escala a 250 µs ou 500 µs; a disposición de 4 niveis e 64 ranuras e o consumo de 4 KB permanecen inalterados, mentres que a duración total representable por volta diminúe ao reducirse a escala. Os prazos de caducidade subescala seguen a vía rápida de nanosegundos precisos: mentres non caduquen, a lista enlazada non se modifica; ao propagarse entre niveis, a lista completa de elementos caducados redistribúese por lotes, mantendo o orde FIFO dentro da mesma ranura. A cancelación por lotes só realiza un novo cálculo tras retirar o valor mínimo actual, evitando así un novo escaneo elemento por elemento.
- Reloxo inercial e ganchos tras o espertar: `now_ns` / `now_ms` leen o reloxo monótono almacenado en caché por cada executor de volta; `wall_clock_us` / `wall_clock_ms` evitan chamadas ao sistema `clock_gettime` de alta frecuencia mediante unha calibración inercial; `register_wake_hook` permite que os conxuntos de conexións ou as máquinas de estados rexistren callbacks de baixo custo para executarse ao regresar dun espertar do kernel.
- Axendamento por grupos ponderados: os grupos de axudante elixen o seguinte elemento segundo o menor tempo de execución virtual escalado; a conversión de cotas usa agora inversos fixos precalculados: abonda cunha multiplicación-acumulación e un desprazamento á dereita para contabilizar o uso, sen recorrer a divisións enteiras. Cada sondeo factura segundo a diferenza do reloxo inercial, cunha fatia cooperativa como límite superior por factura; o tempo no que o sistema operativo preempciona un hilo de núcleo non se contabiliza no grupo preempcionado. Un bloqueo real dentro dun `poll` tamén se conta como unha soa fatia, xa que o bloqueo xa ocupa o núcleo por completo e a tarefa bloqueada debería ser xestionada polo conxunto de bloqueo. Os núcleos que nunca usan grupos de axudante omiten por completo a reinicialización en repouso.
- Recuperación de memoria ociosa: o gancho de recuperación a 1 Hz avanza co bucle; as táboas de ranuras, as piscinas de buffer ou os conductores poden aproveitar iso para devolver memoria física ociosa, sen necesidade dunha tarefa temporizada dedicada; os ganchos almacénanse nunha táboa densa de ranuras con xeración, e tanto o desrexistro como a consulta de actividade son de tempo constante, a instantánea do pulso reutiliza o mesmo búfer e, en execución estable, xa non se aloga; as clases de tamaño ociosas da táboa de ranuras de tarefas tamén colganse deste pulso, e só cando hai efectivamente bloques en caché é cando a próxima hora de recuperación se inclúe no límite de estadia.
- Piscina de bloqueo con activación perezosa: o primeiro traballo bloqueante crea o fío de traballo; despois dun tempo de inactividade, o fío remáta por si mesmo, de modo que os núcleos que non usan a capacidade de bloqueo non deixan fíos residuais. O resultado devólvese por un canal de valor único sen bloqueamento; o lado que agarda fai sondeado sen tomar bloqueamento, e tanto a cancelación como o peche da piscina convértense en erros explícitos.
- Apagado ordenado: o executor pecha primeiro a espertada raíz, logo cancela as tarefas activas, balea a roda de tempo, reúne os fíos de traballo e só ao final libera o controlador; as espertadas tardías só atoparán a señal xa pechada.
- Trilla dúplice `no_std` + `alloc`: a funcionalidade predeterminada `std` provide o reloio do sistema, a piscina de fíos bloqueantes e a conversión de erros da biblioteca estándar; coas funcionalidades predeterminadas pechadas, o núcleo de planificación, a roda de tempo e a caixa de billetes compílanse íntegros, mentres o estado local pásase a manter nunha interface de ranuras unificada. As plataformas bare-metal poden rexistrar un chamadas de retorno de «número de núcleo actual + punteiro de ranura por núcleo» mediante `register_bare_tls_hook`; cando non hai rexistro, cae na ranura estática incorporada do núcleo 0.

## Disposición de ficheiros

- `src/lib.rs`: resumo a nivel de paquete e exportación das interfaces públicas.
- `src/task/`: encabezados de tarefa, contaxes de referencia con sesgo, máquinas de estados e identificadores brutos de tarefa.
- `src/slab.rs`: cachés de ranuras de tarefa por clase de tamaño e núcleo, fragmentación en bloques de páxinas de 16 KiB e reciclaxe a nivel de páxina.
- `src/tls.rs`: ranuras unificadas para o estado local de cada núcleo, datos locais do hilo anfitrión e callbacks de ranuras en modo sen máquina.
- `src/cold_mutex.rs`: exclusión mutua para rutas pouco frecuentes: `Mutex` do anfitrión ou bloqueo de autoespera dun só byte en modo sen máquina.
- `src/portable.rs`: converxencia en situacións de pánico, terminación por desbordamento da contaxe de referencias e retroceso mediante cesión.
- `src/waker.rs`: táboa de espertado de dúas vías, espertadores por préstamo e caixas de entrada de billetes entre núcleos.
- `src/queue/`: anel de listas, listas de desbordamento, orzamento cooperativo e contextos de núcleo.
- `src/sched/`: cooperación por intervalos de tempo, colas de xustiza ponderada e interrupción preemptiva (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: roda temporal, primitivas de sono e tempo de espera, temporización periódica, `TimerSlot` recargable no lugar, enganche de recuperación de 1 Hz (`ReclaimSlot`) e enganche pos-espertar.
- `src/blocking.rs`: conxunto de hilos de bloqueo creados baixo demanda e que saen cando están ociosos (só con `std`).
- `src/blocking_job.rs`: unidade de borrado de tipos para tarefas bloqueantes, ranura de valor único para o resultado e `BlockingHandle` (só `std`).
- `src/stack.rs`: cálculo do límite inferior da pila dos fíos de traballo (`worker_stack_byte`, só `std`).
- `src/exec/`: bucle do executor, reloxos do sistema e orde de peche.
- `src/step.rs`: ponte de avance non bloqueante orientada ao bucle de eventos do anfitrión (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` con control por flanco para o sono de tres estados do núcleo e `TaskWakeRef`, manexo de espertar de conexión directa sen atómicas.
- `src/ui_wake.rs`: `UiWakeBridge`, ponte de espertar da UI do anfitrión con fusión de flancos entre fíos.
- `src/join.rs`: identificadores para unir tarefas e extensión dos resultados.
- `src/comb.rs`: `join`, `try_join`, `select` e `Either` sen asignacións.
- `src/error.rs`: causas de fallo das tarefas.
- `examples/exec_loop.rs`: demostración completa: creación de tarefas fillos, cesión, temporización, bloqueo e limpeza ao pechar.

## Uso e interface

```rust
//! Conducir un `Executor` sobre un backend mock determinista: xerar tarefas,
//! ceder cooperativa, agardar por sleep, interval e timeout, desprazar un
//! peche bloqueante, engadir un gancho de recuperación a 1 Hz e demostrar que, ao despoñer o executor,
//! as tarefas de fondo cancélanse.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Conta o número de pulsos de recuperación recibidos.
struct TickHook {
  /// O número de pulsos recibidos.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Coloca un flag cando a future que o detén descártase.
struct DropProbe {
  /// O flag compartido co fío principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// O valor recollido para a demostración.
struct Summary {
  /// A saída dunha tarefa xerada, lida a través de `JoinResultExt`.
  joined: u32,
  /// A saída dunha tarefa xerada a través da entrada libre.
  nested: u32,
  /// A saída do peche bloqueante desprazado.
  offloaded: u32,
  /// O número de pulsos de recuperación recibidos mentres a future raíz dorme.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A tarefa xerada cede tres veces antes de producir o seu valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // A entrada libre apunta ao contexto no que este fío entrou.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // O peche bloqueante execútase fóra do núcleo e devolve o resultado a través do bucle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un pulso por período, proporcionado pola mesma roda de tempo de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // O sleep interno supera a hora límite, polo que a competición caduca antes.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A tarefa cancelada informa de cancelación en lugar dun valor de retorno.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Despois de que o reloio simulado atravesa un intervalo, o gancho a 1 Hz dispréndese.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A tarefa de fondo estaciona aquí; ao descartar o executor, cancéllase.
    // A sonda captouse na future; polo tanto, unha tarefa que non se sondeou aínda así descártase.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

A demostración completa está en `examples/exec_loop.rs`, executada sobre o backend de probas determinista.

## Interface

### Executor

`Executor<D, C = SystemClock>` vincula por defecto o reloxo do sistema en `std` e combina un contexto nuclear cun controlador; en modo sen SO (`not(feature = "std")`), ao non haber reloxo do sistema, `Executor<D, C>` debe especificar explicitamente o tipo de reloxo. Unha soa implementación xenérica soporta ambas as construcións, e a orde do bucle e do peche escríbese unha soa vez.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: constrúen respectivamente co reloxo do sistema (por defecto ou cun intervalo de tempo especificado), co reloxo do propio controlador ou cun reloxo arbitrario; `new` e `with_tick_ns` só están dispoñibles en `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: obteñen o controlador, o contexto nuclear, o manexo de espertar do bucle, entran no contexto, ou acceden ao control por flanco de sono de `CoreState` dese núcleo.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: crean tarefas no grupo por defecto ou nun `SchedGroup` especificado, e establecen ou leen a cota do grupo de planificación.
- `spawn_blocking`, `set_blocking_cfg`: envían peches bloqueantes e establecen a súa configuración antes de crear o conxunto; ambos só existen en `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: instalan ou leen o orzamento de sondeo; `PollBudget` divídese en orzamento para tarefas cooperativas e orzamento para sondeo ocupado no espazo de usuario. `from_mode` mapea `PollMode::BusyPoll` nunha xanela de xiro que non supere `MAX_BUSY_POLL_US` (50 µs), mentres que as demais estratexias de espera manteñen o orzamento de interrupción; `set_backoff_from_profile` escribe no conxunto global de retroceso a profundidade de xiro e de cesión do perfil de hardware.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: engaden ou eliminan enganches de recuperación de 1 Hz ou devolucións de espertar que se activan tras regresar dunha espera bloqueante.
- `set_ui_wake`, `clear_ui_wake`: instalan ou desinstalan `UiWakeBridge` para fusionar espertares remotos co bucle de eventos da UI do anfitrión, e recargan automaticamente a trabanca de flanco ao comezo de cada `poll_step`.
- `block_on`: conduce a future raíz. Cada ronda comeza limpando os billetes inter-nucleares, avanzando a roda de tempo e o pulso de recuperación, e executando unha roda de presuposto cooperativa; a ruta rápida dun só núcleo entra directamente na seguinte ronda mentres a cola local, os billetes pendentes ou o despertamento da raíz teñan traballo, e só agarda cando os tres están baleiros. Sen temporizadores e cando o conductor `has_dirty_reclaim()` é falso, insírese `None` para un bloqueo infinito; en caso contrario, agárdase de forma acotada ata a hora límite máis próxima. A comprobación de cola local baleira le só a contaxe de lonxitude, sen escanear o anel de listas. Nuna roda sen horas límite, sen ganchos de recuperación e cando o conductor non está suyo, omítese a lectura do reloio e a lectura mantense no último punto de avance; as horas límite relativas e os pulsos periódicos montados despois actualizan primeiro esa lectura a través do reloio antes de resolvéla en tempo absoluto. A reentrada nunha future que se auto-conduce produce un erro directo.
- `poll_step`: avanza non bloqueante unha quenda do orzamento local; a recollida de E/S emprega estritamente `Duration::ZERO` sen bloquear o fío de chamada, e retorna `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` para que o bucle de eventos da UI do anfitrión programe a seguinte planificación.
- Implementa `Clock` e `LocalSpawn`; o destructor pecha a señal, cancela as tarefas, reúne os fíos de traballo e libera o controlador nunha orde fixa.

`SystemClock` ten `Instant` como orixe, a lectura é en nanosegundos monotónicos e exclúe o tempo de hibernación do sistema; só está dispoñible baixo `std`. En bare-metal, a parte chamada introduce o seu propio `Clock` mediante `with_clock`.

### Contexto do núcleo e tarefas

`CoreContext` contén a cola de listamento, a táboa de tarefas activas, a roda de tempo, a caixa de entrada de billetes entre núcleos e o conxunto de bloqueo.

- `new`, `with_now_ns`: créanse desde cero ou desde unha lectura dada.
- `enter`: entra no contexto ata que se destrúa `CoreGuard`; `spawn` e `spawn_in` crean tarefas no grupo por defecto ou nun grupo especificado; `set_group_share` e `group_share` leen e escriben a cota do grupo.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executa unha volta de presuposto de colaboración, corre ata quedar en ociosidade ou só procesa billetes remotos.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanzan e consultan a liña temporal; `next_deadline_ns` le a caché actualizada en cada montaxe, retirada e avance, sen que a consulta prenda a roda temporal.
- `next_slab_reclaim_ns`: indica o seguinte pulso de 1 Hz para a recuperación de ranuras de tarefas baleiras; só retorna un valor cando hai bloques en caché. Se a lectura xa alcanzou `u64::MAX` e un pulso máis provocaría un desbordamento, retorna `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` só existen en `std`.

A cola de listas está controlada por `CoreContext::drive_budget` e `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` e `clear` son detalles internos da disposición do crate. `drive_budget` devolve `DriveStat { polled, has_more }`. `COOP_BUDGET` é o orzamento cooperativo público; a capacidade do anel, o límite de extraccións consecutivas LIFO e as formas fixas son constantes internas da disposición do crate, non identificadas externamente.

- Puntos de entrada libres: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` distribúen tarefas e consultan ou axustan o peso do grupo no contexto actualmente entrante.
- Cesión cooperativa e preemción: `yield_now` devolve `YieldNow` para ceder unha vez e entregar a reordenación ao extremo FIFO; `maybe_yield` devolve `MaybeYield` e só cede cando o corte temporal está esgotado; `need_preempt`, `preempt_slice_ns` e `set_preempt_slice_ns` leen e configuran o corte temporal cooperativo por núcleo (por defecto `DEFAULT_PREEMPT_SLICE_NS`).
- Grupos de planificación ponderados: `SchedGroup` (inclúe `DEFAULT`, `from_raw`, `as_u8`, `index`) identifica o número do grupo, o límite é `MAX_SCHED_GROUP` e o peso por defecto é `DEFAULT_SHARE`.
- Combinadores sen asignación: `join`, `try_join`, `select` e `Either` fixan os operandos na pila do chamador para consultar en paralelo ou competir.
- Manexos de tarefa: `RawTask` ofrece planificación, cancelación, despertar e conexión a nivel de tarefa; `TaskSched` é o contrato do planificador que a tarefa transporta, `TaskHdr` é un cabazo de tarefa fixo de 56 bytes e `current_owner_id` devolve o número do propietario do fío actual.

A tarefa de xuntar que agarda por un `JoinHandle<T>` ordénase polo extremo FIFO a través da notificación de completado, non pola ranura de último despertamento: as tarefas da mesma xerarquía que acaban de rematar solen a rematar na mesma roda, e executar primeiro a parte que xunta só faría que se bloquease de novo. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; baixo `std` ese alias é `io::Result<T>`, e en bare-metal é o `hio_trait::IoResult<T>` independente de aloación; ofrécense `is_finished`, `cancel`, `detach` e `abort`. `JoinResultExt` pon á disposición sobre o resultado `exec_error`, `is_cancelled`, `is_panicked` e `unwrap_or_cancel`, permitindo tratar a cancelación e o pánico de xeito diferenciado.

### Temporización

`TimerWheel` é unha roda temporal de 4 niveis baseada en mapas de bits; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` e `next_deadline_ns` permiten montala, desmontala, avanzala e consultala. `SLOT_CNT` e `WHEEL_SPAN` son constantes internas da disposición do crate; `NS_PER_TICK` é a escala predeterminada pública, mentres que `NS_PER_TICK_NZ` é a súa forma `NonZeroU64` para os construtores de escala. `tick_ns` e `span_ns` informan da escala de execución e da duración máxima representable. `WHEEL_SPAN` sempre se conta en unidades de escala (2²⁴ ticks), polo que `span_ns = WHEEL_SPAN × tick_ns`: con 1 ms predeterminado abarca arredor de 4,7 horas; con 250 µs, arredor de 70 minutos; e con 125 µs, arredor de 35 minutos.

`sleep` e `sleep_until` devolven un `Sleep` cun `TimerNode` integrado, sen asignar memoria; o nodo inicialízase in situ á primeira consulta, polo que un `Timeout` cuxo futuro interno xa está preparado e nunca se consulta só escribe a descrición do prazo final sen construír o nodo, e `node` devolve `None` antes da súa primeira consulta. `timeout` e `timeout_at` devolven `Timeout<F>`, a superación do prazo informa `Elapsed`; `interval` devolve `Interval` e `tick` avanza por ciclos saltando os compases atascados. `Deadline` acepta `Instant` (só `std`) ou lectura en nanosegundos. `TimerSlot` é un slot de temporizador reutilizable que se pode `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` e `poll_elapsed` in situ de forma repetida; rearmar ao mesmo prazo final é unha operación nula.

`now_ns`, `now_ms`, `try_now_ns` e `try_now_ms` leen o reloxo monotónico do contexto entrante actual; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` e `try_set_wall_clock_us` (só `std`) lén e escriben o reloxo Unix de parede con calibración diferida.

`register_reclaim`, `try_register_reclaim` e `unregister_reclaim` xestionan o gancho de reciclaxe a 1 Hz do contexto entrante, con ciclo de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa do número de nodos activados e ganchos executados nun avance. `ReclaimId` rexistra o contexto propietario e a chave de slot con xeración, e é `!Send`; `ReclaimSlot` xestiona no estrutura anfitrión o rexistro idempotente e o baixamento con RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` e `WakeHookId` xestionan callbacks de baixo sobrecarga que se executan inmediatamente despois do retorno da espera do núcleo.

`WeakReclaim<T>` rexistra unha referencia débil de `Rc<T>`; o compás de recollida non alarga a vida do propietario: cada compás só se intenta a promoción unha vez, cando o propietario xa está liberado convértese nunha operación vacía, tanto `is_alive` como `has_reclaim` devolven `false`, e o bucle en espera quédase parado indefinidamente. `new` encapsula o propietario; `is_alive` consulta a vida directamente.

Despois de que o reloxo avance ata `u64::MAX` non existe o seguinte compás: a consulta do prazo final de reciclaxe devolve `None`, a activación trátase como sen prazo, o bucle non xira en baleiro sen sobrecarga e os ganchos non se executan repetidamente en cada volta.

### Conxunto de bloqueo

A piscina de bloqueo sitúase na súa totalidade baixo a funcionalidade `std`. `BlockingPool` crea o primeiro fío de traballo só na primeira `spawn`; os fíos que superen `idle_timeout` en ocio rematan por si mesmos.

- `new(cfg)`, `with_wake(cfg, wake)`: crea un banco segundo a configuración; o segundo achega unha fonte de despertado do bucle.
- `spawn`: entrega un pechado e devolve `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observa contadores ou pecha o conxunto.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: límite por defecto `DEFAULT_MAX_THREAD`, espera por defecto `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` é un gancho que cada fío de traballo executa unha vez antes da primeira tarefa, por defecto sen operación; a plataforma pode usalo para establecer enlazamento de núcleo de eficiencia ou QoS en segundo plano.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>`, ofrece `is_finished`, `cancel` e `abort`; descartar a manxa cancela a tarefa.
- `spawn_blocking`, `try_spawn_blocking` e `worker_stack_byte`: entregoa un cierre ao contexto entrante actual, ou calcula o piso mínimo da pila do fío de traballo (mínimo 8 MiB, responde a `RUST_MIN_STACK`).

### Espertada entre núcleos e erros

- `WakeDrainQueue` e `WakeReturn`: `WakeDrainQueue` é a caixa de billetes do fío propietario, `set_remote_wake` instala unha fonte de despertar en bucle; `WakeReturn` é o manexo de produtor entregado ao fío remoto. Os billetes inter-núcleo caen directamente no punteiro da caixa do rexistro de tarefa, sen pasar por ningún rexistro nin bloqueos; a caixa reutilízase por xeración, os billetes con xeración desaxustada devólvense inalterados ao emisor e cando se destrúe o contexto, volve ao pool de reutilización dentro do proceso.
- `CoreState` e `TaskWakeRef`: `CoreState` encapsula o control de flanco de sono inter-fíos, exporta as catro constantes de estado `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` e `CORE_PENDING`; `TaskWakeRef` é un manexo de despertar directo sen átomo de 8 bytes, construído no fío propietario, cunha activación e liberación sen átomo.
- `UiWakeBridge`: agrupa os sinais de despertar inter-fíos arredor do `UiWakeAdapter` da plataforma, e ofrece `new`, `adapter`, `is_armed` e `rearm_latch`.
- `BareCoreTlsSlot` e `register_bare_tls_hook`: dispoñible só baixo `not(feature = "std")`, para publicar slots estáticos por núcleo e callbacks en plataformas a pé.
- `ExecError`：distingue entre cancelación da tarefa, pánico da tarefa, ausencia de executor e executor pechado; baixo `std` convértese en `std::io::Error`, e en modo bare metal convértese en `hio_trait::IoError`, codificando ademais a causa concreta no campo de código do sistema orixinal, polo que `JoinResultExt` aínda pode distinguir entre cancelación e pánico. `TaskWakeRef` mantén un manexo atómico de 8 bytes, e `TaskHdr` mantén 56 bytes; ambos quedan fixados mediante `assert_size!` en tempo de compilación.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
