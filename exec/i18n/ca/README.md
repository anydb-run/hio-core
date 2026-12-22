# hio_exec

El nucli de planificació mononuclear de hio. Un fil del sistema operatiu ocupa exclusivament un nucli d'execució; les tasques, les cues de llestos, la roda de temporitzadors i els piscs de bloqueig pertanyen tots a aquest fil. El circuit crític de planificació no fa servir panyos ni emet instruccions atòmiques.

Proporciona tres coses a les capes superiors: crear i despertar tasques, despertar tasques segons un límit de temps, i delegar crides bloquejants en fils fora del nucli. Els esdeveniments de completament els injecta el conductor de la banda de la crida, de manera que el mateix nucli pot executar-se tant en conductors de plataformes reals com en un backend de proves determinista de memòria pura.

## Avaluació del rendiment

${ ./bench.md }

## Característiques principals

- Comptació de referències amb biaix: la capçalera de tasca de 56 bytes utilitza un comptador normal al fil propietari; només els despertadors clonats entre nuclis fan servir el comptador remot; el despertar local, el clonat i l'alliberament són lectures i escriptures normals.
- Cau de tasques per pàgines: cinc classes de mida de 128 a 2048 octets es tallen en blocs alineats a 16 octets a partir de pàgines de 16 KiB; cada nucli guarda en memòria cau els blocs lliures; els circuits crítics de derivació i finalització no emeten instruccions atòmiques, i l'adreça no canvia durant el temps de vida de la tasca; quan tots els blocs d'una pàgina completa es devolven, la pàgina es lliura directament al distribuïdor global; una classe de mida que no s'ha utilitzat durant un cicle de 1 Hz també es buida de nou a la pàgina, de manera que un nucli inactiu no reté memòria durant temps excessius. Els futurs amb requeriments d'alineament superiors a 16 octets retrocedeixen a la distribució de memòria dinàmica.
- Activació arrel sense àtoms: l'activador del futur arrel de `block_on` situa el comptador de referències i el bit d'activació en cèl·lules ordinàries del fil propietari; les activacions locals, les clonacions i les alliberaments no emeten instruccions atòmiques; només els activadors clonats a un altre fil es promouen a referències fortes i noten el cicle mitjançant camps atòmics. Les activacions entre nuclis s'emetten a través d'un lloc de ganxo sense panyos; ja no es fa servir un pany per a cada activació. Quan s'envia la senyal de tancament, primer s'espera que les senyals inter-nucli en curs finalitzin; després, les referències locals restants es converteixen en un comptador de referències fortes, i els activadors tardans els recull el darrer fil que els allibera.
- Entrada única al cicle: l'executor fa només una entrada de context per torn; els tals d'activació, l'avanç del temps i l'impuls de tasques reutilitzen el mateix estat d'entrada; un torn sense temporitzadors mostra una mostra de recollida del rellotge cada 64 torns, i els cicles inactius o purament locals ja no criden el rellotge cada torn.
- Gir adaptatiu impulsat per activacions remotes: només quan realment s'ha retornat un tal entre nuclis, o quan el futur arrel ha observat una activació remota, el pressupost d'aturada es reinicia a `SHORT_SPIN_CNT`; cada gir que no troba feina es redueix per la meitat. Un cicle d'E/S mononuclear pur, per tant, fa zero girs abans de la espera al nucli, i quan un productor remot fa un esclat, aprofita la següent activació immediatament després.
- Les tasques no mantenen referències: les tasques derivades pel context del nucli només registren el número de context, el punter de la bústia i la generació; la creació i l'alliberament estalvien un compt de referències cadascun; els tals inter-nucli arriben directament a aquesta bústia, sense escanear el registre global. La bústia es reutilitza per generació; els tals caducats tornen al remitent, de manera que els activadors tardans no escriuen en un context nou.
- Cua de tasques preparades sense allocacions: un anell fix de 2 KB resideix permanentment a la memòria cau de primer nivell; a més, hi ha un cau de despertar recent i una llista enllaçada intrusiva d'estopament que reutilitza camps de la capçalera de tasca; quan retrocedeix el pic, la cua torna a la seva ocupació fixa.
- Temporització en temps constant: la roda de temps de mapa de bits de quatre nivells i 64 ranures ocupa un total de 4 KB; el següent termini es calcula una sola vegada mitjançant la rotació del mapa de bits i el recompte dels zeros finals, ometent totes les ranures buides; s'ofereix també un `TimerSlot` independent que es pot reinstal·lar i cancel·lar in situ. `with_tick_ns` permet canviar la tick a 250 µs o 500 µs, sense alterar la disposició de quatre nivells amb 64 ranures ni l'ocupació de 4 KB; la durada màxima representable per una volta completa es redueix en proporció a la tick. Els terminis sub-tick segueixen el camí ràpid de nanosegons precisos: mentre no s'hagi assolit el termini, la llista enllaçada no es modifica; en un enllaç entre nivells, tota la llista de terminis vençuts es redistribueix en massa, mantenint l'ordre FIFO dins de cada ranura. La cancel·lació en massa només recalcula una vegada després d'eliminar el valor mínim actual, evitant una nova exploració element per element.
- Rellotge de paret inercial i ganxos postdespert: `now_ns` / `now_ms` llegeixen el rellotge monòton emmagatzemat en memòria cau de l'executor de cada volta; `wall_clock_us` / `wall_clock_ms` utilitzen calibració inercial per evitar trucades de sistema `clock_gettime` de alta freqüència; `register_wake_hook` permet que un grup de connexions o una màquina d'estats registri, per generació, retornables de baix cost després del retorn del despert del nucli.
- Planificació per grups ponderats: els grups auxiliars de planificació trien l'opció amb el temps d'execució virtual escalat mínim; la conversió de quotes passa a utilitzar recíprocs fixos precalculats, de manera que la facturació es fa amb una única multiplicació-acumulació i un desplaçament a la dreta, sense divisions enteres; cada sondeig es factura segons la diferència del rellotge de paret, amb un tall cooperatiu com a límit superior per facturació; el temps durant el qual el sistema operatiu desplaça un fil de nucli no es registra en el grup desplaçat; un bloqueig real dins de `poll` també es registra com un únic tall, ja que ha ocupat exclusivament tot el nucli i la tasca bloquejada hauria d'haver-se delegat al grup de bloqueig; els nuclis que mai no utilitzen grups auxiliars ometen completament la reinicialització en estat inactiu.
- Recollida de memòria inactiva: el ganxo de recollida de 1 Hz avança amb el cicle; les taules de llocs, els piscs de búfers o els controladors en poden aprofitar per devolver memòria física lliure, sense necessitat d'una tasca de temporització dedicada; els ganxos es desen en una taula de llocs densa amb generació, i tant el registre com la consulta de viabilitat són en temps constant; la instantani del cicle reutilitza el mateix buffer, i en estat estable ja no s'assigna; les classes de mida lliures de la taula de llocs de tasques també es penjen d'aquest cicle, i només quan realment hi ha blocs en memòria cau s'inclou el proper temps de recollida en el límit d'aturada.
- Inici diferit del pis de bloqueig: el primer fil de treball només es crea quan arriba la primera tasca de bloqueig; un cop excedeix el temps d'inactivitat, el fil surt per si sol; els nuclis que no fan servir la capacitat de bloqueig no deixen fils residus; el resultat es devolup a través d'un canal de valor únic sense panyos; la part que espera no fa servir panyos en fer sondeig, i tant la cancel·lació com el tancament del pis es converteixen en errors explícits.
- Tancament ordenat: l'executor primer tanca el despertar arrel, a continuació cancel·la les tasques actives, buida el rodat de temps i reunifica els fils de treball, i finalment lliura el conductor; els desperts tardans només arribaran a la senyal ja tancada.
- `no_std` + `alloc` en doble via: el caràcter per defecte `std` proporciona el rellotge del sistema, el pis de fils de bloqueig i la conversió d'errors de la biblioteca estàndard; en desactivar el caràcter per defecte, el nucli de planificació, la roda de temporitzadors i la bústia de tals es compilen íntegrament; l'estat local el porta ara una interfície unificada de lloc; les plataformes bare metal poden registrar mitjançant `register_bare_tls_hook` un callback de "número de nucli actual + punter de lloc per nucli"; si no s'ha registrat, es retrocedeix al lloc estàtic integrat del nucli 0.

## Disposició dels fitxers

- `src/lib.rs`: ressenya a nivell de paquet i exportació de la interfície pública.
- `src/task/`: capçaleres de tasques, recompte de referències amb desplaçament, màquines d'estat i manetes de tasques primitives.
- `src/slab.rs`: memòries cau de ranures de tasques per classe de mida i per nucli, divisions de pàgines de 16 KiB i recuperació a nivell de pàgina.
- `src/tls.rs`: ranures unificades per a l'estat local del nucli, dades locals del fil amfitrió i retornables de ranures en mode brut.
- `src/cold_mutex.rs`: exclusió mútua per a camins freds: `Mutex` de l'amfitrió o bloqueig d'espera d'un sol byte en mode brut.
- `src/portable.rs`: convergència en pànic, terminació per desbordament del recompte de referències i retrocés en cedir l'execució.
- `src/waker.rs`: taula de despertadors de doble camí, despertadors prestats i bústies de tiquets entre nuclis.
- `src/queue/`: anell de tasques preparades, llistes enllaçades de desbordament, pressupost cooperatiu i context del nucli.
- `src/sched/`: Preemptió cooperativa per rodolles de temps i cues d'equitat ponderada (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Roda de temporització, primitives de son i temps d'espera, temporització periòdica, `TimerSlot` recarregable in situ, ganxo de recuperació d'1 Hz (`ReclaimSlot`) i ganxo posterior a l'activació.
- `src/blocking.rs`: grup de fils de bloqueig creat sota demanda i eliminat en estat inactiu (només amb `std`).
- `src/blocking_job.rs`: Unitat d'eliminació de tipus per a tasques bloquejants, ranura de valor únic per a resultats i `BlockingHandle` (només `std`).
- `src/stack.rs`: Càlcul del límit inferior de la pila dels fils de treball (`worker_stack_byte`, només `std`).
- `src/exec/`: bucle de l'executor, rellotge del sistema i ordre d'apagada.
- `src/step.rs`: Pont d'impulsió no bloquejant de pas únic orientada al bucle d'esdeveniments de l'amfitrió (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: Estat de nucli de tres estats amb control per flancs de son (`CoreState`) i mànec d'activació directa sense operacions atòmiques (`TaskWakeRef`).
- `src/ui_wake.rs`: Pont d'activació de la interfície d'usuari de l'amfitrió amb fusió de flancs entre fils (`UiWakeBridge`).
- `src/join.rs`: manetes per unir-se a tasques i ampliació de resultats.
- `src/comb.rs`: `join`, `try_join`, `select` i `Either` sense assignació.
- `src/error.rs`: causes d'error de les tasques.
- `examples/exec_loop.rs`: demostració completa: derivació de tasques, cessió d'execució, temporització, bloqueig i neteja en apagar.

## Ús i interfícies

```rust
//! Impulsar un `Executor` sobre un backend mock determinista: derivar tasques,
//! cessions col·laboratives, esperar `sleep`, `interval` i `timeout`, descarregar un
//! tancament de bloqueig, muntar un ganxo de recollida de 1 Hz i demostrar que en destruir l'executor
//! les tasques en segon pla es cancel·len.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Compta el nombre de cicles de recollida rebuts.
struct TickHook {
  /// Nombre de cicles rebuts.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Estableix un senyal quan el futur que el manté es descarta.
struct DropProbe {
  /// Senyal compartit amb el fil principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valor de recollida per a la demostració.
struct Summary {
  /// Sortida de la tasca derivada, llegida mitjançant `JoinResultExt`.
  joined: u32,
  /// Sortida de la tasca derivada per l'entrada lliure.
  nested: u32,
  /// Sortida del tancament de bloqueig descarregat.
  offloaded: u32,
  /// Nombre de cicles de recollida rebuts durant el son del futur arrel.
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
    // La tasca derivada cedeix tres vegades abans de produir el valor.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'entrada lliure apunta al context en el que el fil actual ha entrat.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // El tancament de bloqueig s'executa fora del nucli i el resultat es devolup a través del cicle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un cicle per període, proporcionat per la mateixa roda de 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // El `sleep` intern supera el termini, per la qual cosa la cursa caduca primer.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tasca cancel·lada informa de la cancel·lació en lloc del valor de retorn.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Després que el rellotge simulat superi un interval, el ganxo de 1 Hz es dispara.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tasca en segon pla s'atura aquí; en descartar l'executor, es cancel·la.
    // La sondeja és capturada pel futur, de manera que una tasca no sondejada la descartarà igualment.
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

Vegeu la demostració completa a `examples/exec_loop.rs`, que s'executa sobre un backend de proves determinista.

## Interfícies

### Executor

`Executor<D, C = SystemClock>` s'enllaça per defecte al rellotge del sistema en `std` i combina un context de nucli amb un controlador; en l'entorn sense sistema operatiu `not(feature = "std")` no hi ha rellotge del sistema, per tant `Executor<D, C>` ha d'especificar explícitament el tipus de rellotge. Una única implementació genèrica admet ambdues construccions, i l'ordre del bucle i de tancament només s'escriu una vegada.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock` i `with_clock_and_tick_ns`: creïn una instància respectivament amb el rellotge del sistema (amb resolució de roda predeterminada o especificada), el rellotge del propi controlador o qualsevol rellotge; `new` i `with_tick_ns` només estan disponibles amb `std`.
- `driver`, `ctx`, `local_wake`, `enter` i `core_state`: recuperin el controlador, el context de nucli
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: deriven tasques en el grup per defecte o en un `SchedGroup` especificat, i configuren o llegeixen la quota del grup de planificació.
- `spawn_blocking`, `set_blocking_cfg`: envien tancaments bloquejants i estableixen la seva configuració abans de crear el pool; ambdós només existeixen sota `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: instal·len o llegeixen el pressupost de sondeig; `PollBudget` es divideix en pressupost per a tasques cooperatives i pressupost de sondeig actiu en espai d'usuari; `from_mode` mapeja `PollMode::BusyPoll` a una finestra d'espiració no superior a `MAX_BUSY_POLL_US` (50 µs), mentre que les estratègies d'espera restants mantenen el pressupost d'interrupcions; `set_backoff_from_profile` escriu la profunditat d'espiració i de cessió del perfil de maquinari a la configuració global de retrocés.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: afegixen o eliminen galls de recuperació a 1 Hz o callbacks d'activació que es disparen en tornar d'una espera bloquejant.
- `set_ui_wake`, `clear_ui_wake`: instal·len o desinstal·len `UiWakeBridge`, combinen i disparen el cicle d'esdeveniments de la UI amfitriona en activar-se des de remot, i reinstal·len automàticament el blocador de flanc a l'inici de cada `poll_step`.
- `block_on`: impulsa el futur arrel. Cada torn primer es buiden els tals inter-nucli, s'avancen la roda de temporitzadors i el cicle de recollida, i s'executa un torn de pressupost col·laboratiu; el circuit ràpid mononuclear entra directament al torn següent si la cua local, els tals pendents o l'activació arrel encara tenen feina; només quan els tres estan buits s'espera. Sense temporització i quan el controlador té `has_dirty_reclaim()` fals, es passa `None` per bloquejar indefinidament; en cas contrari, s'espera de forma acotada fins al termini més proper. La comprovació de cua local buida només llegeix el comptador de longitud, sense escanejar l'anell de llestos. En un torn on la roda no té terminis ni ganxos de recollida i el controlador no està brut, s'omet la lectura del rellotge; la lectura roman a la posició de l'últim avenç; els terminis relatius i els cicles periòdics muntats després primer actualitzen aquesta lectura amb el rellotge i després es resolen a temps absolut. Reentrar dins d'un futur que s'impulsa a si mateix retorna un error directament.
- `poll_step`: avança un cicle de pressupost local de manera no bloquejant; la recollida d'E/S utilitza estrictament `Duration::ZERO` sense bloquejar el fil d'execució cridador, i retorna `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` perquè el cicle d'esdeveniments de la UI amfitriona programi la propera planificació.
- Implementa `Clock` i `LocalSpawn`; la destrucció tanca la senyal, cancel·la les tasques, reunifica els fils de treball i lliura el conductor en un ordre fix.

`SystemClock` utilitza `Instant` com a origen; les lectures són nanosegons monòtons, excloent el temps d'hibernació del sistema; només es proporciona sota `std`. En bare metal, el trucador hi passa el propi `Clock` mitjançant `with_clock`.

### Context del nucli i tasques

`CoreContext` conté la cua de tasques preparades, la taula de tasques actives, el rodat de temps, la bústia de tiquets entre nuclis i el pool de bloqueig.

- `new`, `with_now_ns`: creen des de zero o amb una lectura donada.
- `enter`: entra en el context fins que es destrueixi `CoreGuard`; `spawn` i `spawn_in` deriven tasques en el grup per defecte o en el grup especificat; `set_group_share` i `group_share` llegir i escriuen la quota del grup.
- `drive_budget`, `drive_until_idle`, `drain_remote`: executen un cicle de pressupost de cooperació, fins a l'inactivitat, o només processen tiquets remots.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avancen i consulten la línia temporal; `next_deadline_ns` llegeix una memò cau que es refresca a cada muntatge, desmuntatge i avanç, i la consulta en si mateixa no pren la roda temporal.
- `next_slab_reclaim_ns`: el proper bat a 1 Hz per a la recuperació de lliure de les ranures de tasques; només retorna un valor si hi ha blocs en memò cau; retorna `None` quan la lectura ha arribat a `u64::MAX` i un bat més provocaria desbordament.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` només existeixen sota `std`.

La cua de tasques preparades està controlada per `CoreContext::drive_budget` i `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` i `clear` són detalls de disposició interns del crate. `drive_budget` retorna `DriveStat { polled, has_more }`. `COOP_BUDGET` és el pressupost cooperatiu públic; la capacitat de l'anell, el límit màxim d'extraccions LIFO i les formes fixes són constants de disposició internes del crate, no exposades per nom extern.

- Punts d'entrada lliures: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` deriven tasques i consulten o ajusten el pes del grup en relació amb el context actualment actiu.
- Col·laboració de cesió i preemptió: `yield_now` retorna `YieldNow` per cedir el control una vegada i lliurar la reordenació al costat FIFO; `maybe_yield` retorna `MaybeYield` i només cedeix el control quan s'esgota el fragment de temps; `need_preempt`, `preempt_slice_ns` i `set_preempt_slice_ns` llegeixen i configuren el fragment de temps col·laboratiu de cada nucli (per defecte, `DEFAULT_PREEMPT_SLICE_NS`).
- Grups de planificació ponderats: `SchedGroup` (que inclou `DEFAULT`, `from_raw`, `as_u8` i `index`) identifica el número del grup, amb un límit màxim de `MAX_SCHED_GROUP`, i el pes per defecte és `DEFAULT_SHARE`.
- Combinadors sense allocació: `join`, `try_join`, `select` i `Either` realitzen sondejos concurrents o curses amb un nombre fix d'operands a la pila del cridador.
- Manegadors de tasques: `RawTask` ofereix planificació, cancel·lació, activació i connexió a nivell de tasca; `TaskSched` és el contracte de planificador que porta la tasca; `TaskHdr` és un capçal de tasca fix de 56 bytes, i `current_owner_id` retorna el número de propietari del fil actual.

La tasca de convergència que espera `JoinHandle<T>` es programa a l'extrem FIFO mitjançant la notificació de finalització en lloc del lloc d'activació més recent: les tasques del mateix nivell que acaben de finalitzar solen concloure al mateix torn; fer anar primer la part que convergeix només la faria bloquejar de nou. `JoinHandle<T>` implementa `Future<Output = ExecResult<T>>`; sota `std` aquest àlies és `io::Result<T>`, i en bare metal és l'`hio_trait::IoResult<T>` independent d'assignacions; proporciona `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` ofereix sobre el resultat `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, permetent tractar la cancel·lació i el pànic de manera diferenciada.

### Programació temporal

`TimerWheel` és una roda de temps de mapa de bits de quatre nivells; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` i `next_deadline_ns` cobreixen la instal·lació, la revocació, l'avançament i la consulta. `SLOT_CNT` i `WHEEL_SPAN` són constants de disposició internes del crate; `NS_PER_TICK` és la tick predeterminada pública i `NS_PER_TICK_NZ` n'és la forma `NonZeroU64` utilitzada pel constructor de tick. `tick_ns` i `span_ns` informen de la tick en execució i de la durada màxima representable. `WHEEL_SPAN` sempre es compta en ticks (2²⁴ pulsacions), de manera que `span_ns = WHEEL_SPAN × tick_ns`: amb el valor predeterminat d'1 ms, representa aproximadament 4,7 hores; amb 250 µs, uns 70 minuts; i amb 125 µs, uns 35 minuts.

`sleep` i `sleep_until` retornen un `Sleep` amb un `TimerNode` integrat, sense assignar memòria; el node s'inicialitza in situ en el primer sondeig, de manera que el futur intern ja està llest, el `Timeout` que mai no sondeja només escriu la descripció de la data límit sense construir cap node, i `node` retorna `None` abans del seu primer sondeig. `timeout` i `timeout_at` retornen `Timeout<F>`; la caducitat emet `Elapsed`; `interval` retorna `Interval`, i `tick` avança per períodes i salta els ticks acumulats. `Deadline` accepta un `Instant` (només `std`) o una lectura en nanosegons. `TimerSlot` és una ranura de temporitzador reutilitzable que es pot armar in situ de manera repetida amb `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` i `poll_elapsed`; reinstal·lar-la amb la mateixa data límit és una operació buida.

`now_ns`, `now_ms`, `try_now_ns` i `try_now_ms` llegeixen el rellotge monòton del context actualment entrat; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` i `try_set_wall_clock_us` (només `std`) llegeixen i escriuen el rellotge de paret Unix calibrat de manera diferida.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` gestionen els ganxos de recuperació de 1 Hz del context actualment entrat, amb un període de `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` informa del nombre de nodes activats i del nombre de ganxos executats en una avançada. `ReclaimId` registra el context propietari i la clau de la ranura amb generació, i és `!Send`; `ReclaimSlot` gestiona, dins de l'estructura amfitriona i mitjançant RAII, el registre idempotent i la desregistració al destructor. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` i `WakeHookId` gestionen cridades de retorn de baix cost que s'executen immediatament després que el nucli torni d'un bloqueig.

`WeakReclaim<T>` redueix `Rc<T>` a referència feble abans de registrar; el compàs de recollida no allarga la vida de l'amo: cada compàs només intenta una promoció, i quan l'amo ja s'ha alliberat esdevé una operació nul·la; tant `is_alive` com `has_reclaim` tornen `false`, i el bucle ocios queda immobilitzat indefinidament a partir d'això. `new` encapsula l'amo; `is_alive` consulta l'estat de vida directament.

Quan el rellotge ha avançat fins a `u64::MAX` no existeix el tick següent: les consultes de la data límit de recuperació retornen `None`, els desencadenaments es tracten com si no tinguessin data límit, el bucle no gira en buit amb un temps de límit zero i els ganxos no s'executen repetidament en cada ronda.

### Pool de bloqueig

El pis de bloqueig en conjunt es troba sota el caràcter `std`. `BlockingPool` només crea el primer fil de treball en la primera `spawn`; els fils que excedeixen `idle_timeout` d'inactivitat surten per si sols.

- `new(cfg)` i `with_wake(cfg, wake)`: creen la piscina segons la configuració; la segona inclou una font d'activació del bucle.
- `spawn`: envia el tancament i retorna `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observen els comptadors o tanquen el pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: el límit predeterminat és `DEFAULT_MAX_THREAD` i el temps d'inactivitat predeterminat és `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` és un ganxo que cada fil de treball executa una vegada abans de la primera tasca, sense cap operació per defecte; la plataforma el pot utilitzar per configurar l'assignació a nuclis d'eficiència energètica o la QoS en segon pla.
- `BlockingHandle` implementa `Future<Output = io::Result<R>>` i ofereix `is_finished`, `cancel` i `abort`; descartar el mànec cancel·la la tasca.
- `spawn_blocking`, `try_spawn_blocking` i `worker_stack_byte`: envien un tancament al context actualment entrat, o calculen el límit inferior de la pila dels fils de treball (almenys 8 MiB, en resposta a `RUST_MIN_STACK`).

### Despert entre nuclis i errors

- `WakeDrainQueue` i `WakeReturn`: `WakeDrainQueue` és la bústia de rebuda de tiquets del costat del fil propietari, i `set_remote_wake` instal·la una font de
- `CoreState` i `TaskWakeRef`: `CoreState` encapsula el control d'activació per cantó de l'estat de son entre fils i exporta les quatre constants d'estat `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` i `CORE_PENDING`; `TaskWakeRef` és un manipulador de reactivació directa de 8 bytes sense operacions atòmiques, i la construcció, la reactivació i l'alliberament al fil propietari són tots sense atòmics.
- `UiWakeBridge`: combina senyals de reactivació entre fils al voltant de l'`UiWakeAdapter` de la plataforma i ofereix `new`, `adapter`, `is_armed` i `rearm_latch`.
- `BareCoreTlsSlot` i `register_bare_tls_hook`: només disponibles sota `not(feature = "std")`, per publicar ranures estàtiques per nucli i callbacks en plataformes bare-metal.
- `ExecError`: distingeix entre cancel·lació de la tasca, pànic de la tasca, absència d'executor i tancament de l'executor; en entorn `std` es converteix en `std::io::Error`, i en entorn bare-metal es converteix en `hio_trait::IoError`, codificant alhora la causa específica en el camp de codi del sistema original, de manera que `JoinResultExt` encara pot distingir entre cancel·lació i pànic. `TaskWakeRef` manté un manipulador atòmic de 8 bytes, i `TaskHdr` manté 56 bytes; ambdós estan fixats mitjançant `assert_size!` en temps de compilació.

## Detall de l'avaluació del rendiment

${ ./bench/detail.md }
