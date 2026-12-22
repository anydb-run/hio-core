# hio_exec

De enkernal-schikkingskern van hio. Een besturingssysteemthread bezit exclusief één uitvoerkern: taken, de klaarwacht, het tijdwiel en de blokkerende pool behoren allemaal tot die thread. De schikkings-hot-path gebruikt geen sloten en stuurt geen atomaire instructies.

Het biedt aan de bovenliggende laag drie mogelijkheden: een taak aanmaken en wakker maken, een taak op deadline wakker maken, en blokkerende oproepen uitbesteden aan draden buiten de kern. Completiemodificaties worden door de driver van de aanroeper geleverd, zodat dezelfde kernel zowel op een echte platformdriver als op een zuiver in-memory deterministische testbackend kan draaien.

## Prestatietest

${ ./bench.md }

## Kernkenmerken

- Geforceerde referentiecounting: de 56-byte taakheader gebruikt in de eigenaardraad een gewone teller; alleen de over de kern geklonde wakers gaan via de externe teller. Lokaal wakker maken, klonen en vrijgeven zijn gewone lees/schrijfbewerkingen.
- Paginerende taaksloten: vijf grootteklassen van 128 tot 2048 byte, in 16-byte uitlijningen uit 16 KiB-pagina's gesneden; elke kern cacheert vrije blokken; de hot-paths voor afleiding en voltooiing sturen geen atomaire instructies; adressen blijven stabiel gedurende de levensduur van de taak. Wanneer alle blokken in een pagina zijn geretourneerd, wordt de pagina rechtstreeks teruggegeven aan de globale toewijzer; grootteklassen die langer dan één volledige 1 Hz-slaag onbenut zijn, spoelen eveneens de gecachte blokken terug naar de pagina, zodat inactieve kernen geen geheugen voor langdurig vasthouden. Futures met uitlijningsvereisten boven de 16 byte vallen terug op aparte staptoewijzing.
- Zero-atomic root wakeup: de wake-up-handler voor de `block_on`-root-future plaatst de referentieteller en de wake-up-bit in een gewone cel van de eigenaarsthread; lokale wake-up, clonen en vrijgeven sturen allen geen atomaire instructies; alleen wake-up-handlers die naar andere threads zijn gekloond worden opgewaardeerd naar sterke referenties en gemeld via het atomaire veld. Inter-kern wake-ups worden uitgezonden via een lock-free hook-slot, er wordt niet meer per wake-up gesloten; bij de shutdown-signalering worden eerst de in-flight inter-kern signalen afgehandeld, waarna de resterende lokale referenties omgerekend worden naar sterke referentietellingen en vertraagde wake-up-handlers worden opgehaald door de laatste thread die ze vrijgeeft.
- Enkele entry-loop: de executor voert per ronde slechts één context-entry uit; wake-up-tickets, tijdsvoortgang en taaksturing delen dezelfde entry-status; rondes zonder timers monsteren de klok per 64-rondenslaag op een luizige manier, en inactieve of puur lokale loops roepen niet meer per ronde de klok aan.
- Door remote wake-ups gedreven adaptieve spin: pas als er daadwerkelijk tickets inter-kern zijn teruggevloeden, of als de root-future een remote wake-up heeft waargenomen, wordt het parkbudget gereset naar `SHORT_SPIN_CNT`; elke spin die geen werk aantikt halveert dit. Een puur enkernal I/O-loop draait dus nul spins vóór de kernel-wacht, en vangt na een remote-producent-uitbarsting de onmiddellijk daaropvolgende wake-up op.
- Taken dragen geen referenties: via de kerncontext afgeleiden taken registreren alleen de context-ID, inbox-pointer en generatie; generatie en vrijgave besparen elk één referentietelling. Inter-kern tickets vallen direct in die inbox; er wordt niet meer in de globale registratietabel gezoekt. Inboxes worden per generatie hergebruikt; verlopen tickets worden aan de afzender teruggestuurd, zodat vertraagde wake-up-handlers niet in een nieuwe context schrijven.
- Zero-allocation ready-wachtrij: een 2 KB vaste ring resideert in L1-cache, aangevuld met een most-recent-wake-up slot en een invasieve overflow-lijst die taakheader-velden hergebruikt; na een piek keert de wachtrij terug naar de vaste bezetting.
- Constant-time timing: een vier-niveau bitmap-tijdswiel met 64 slots beslaat in totaal 4 KB. De volgende deadline wordt in één stap berekend via bitmapprotaties en tellen van trailing zeros, waarbij alle lege slots worden overgeslagen. Daarnaast wordt een onafhankelijke `TimerSlot` aangeboden die ter plaatse kan worden herladen en geannuleerd. `with_tick_ns` kan de tick afstellen op 250 µs of 500 µs; de vier-niveau-indeling met 64 slots en de bezetting van 4 KB blijven ongewijzigd, terwijl de maximaal representeerbare duur per volledig wiel afneemt naarmate de tick korter wordt. Sub-tick-deadlines volgen een exacte nanoseconde-snelpad; zolang de deadline nog niet is bereikt blijft de linked list ongewijzigd, en bij cascade over niveaus wordt de volledige vervallen lijst in één batch opnieuw verdeeld, terwijl binnen één slot de FIFO-volgorde wordt behouden. Massale annulering recalculeert slechts één keer na het verwijderen van de huidige minimale waarde, zodat herhaald scannen per item wordt vermeden.
- Inertiële wall clock en hooks na ontwaken: `now_ns` / `now_ms` lezen de per executorronde gecachte monotone klok. `wall_clock_us` / `wall_clock_ms` vermijden frequente `clock_gettime`-systemoproepen via inertiële kalibratie. `register_wake_hook` laat connection pools of state machines toe om per generatie low-overhead callbacks te registreren die na de return van de kernelwake worden aangeroepen.
- Gewogen groepsplanning: de ondersteunende planningsgroep selecteert op basis van de minimaal geschaalde virtuele runtime. De quota-omrekening maakt gebruik van vooraf berekende vaste-komma-reciproken; één multiply-add en één right shift volstaan voor facturering, zonder geheeltallige deling. Elke polling wordt gefactureerd op basis van het wall-clock-verschil, waarbij de collaboratieve time slice als bovengrens geldt. De tijd dat een core-thread door het OS wordt gepreempted, wordt niet aan de gepreempted groep toegekend. Echte blokkering binnen `poll` wordt eveneens slechts als één slice geregistreerd, omdat de thread de hele core exclusief bezet en de blokkerende taak in principe aan de blokkeringspool zou moeten worden overgelaten. Cores die nooit ondersteunende groepen hebben gebruikt, slaan de idle-reset volledig over.
- Inactieve geheugenherstel: de 1 Hz-reclaim hook stevent met de loop mee; slottabellen, bufferpools of drivers kunnen hiermee inactief fysiek geheugen teruggeven zonder een gewijde getimerde taak nodig te hebben. Hooks staan in een dichte slottabel met generaties; deregistratie en liveness-checks zijn constantetijd; slag-snapshots hergebruiken dezelfde buffer, zodat stabiele draaitijd niets meer toewijst. De inactieve grootteklassen van de taakslottabel hangen eveneens aan deze slag, en de volgende herstel-tijd wordt alleen in de park-uitloop opgenomen als er daadwerkelijk gecachte blokken zijn.
- Lazy-start blokkerende pool: de eerste blokkerende taak creëert de worker-thread; na inactieve timeout sluiten de threads zichzelf. Kernen die de blokkerende functionaliteit niet hebben gebruikt, laten geen threads achter. Resultaten komen terug via een lock-free single-value-kanaal; de wachtende kant polst zonder te sluiten; annulering en pool-sluitering worden omgezet in expliciete fouten.
- Geordene afsluiting: de executor sluit eerst de root wake-up, annuleert daarna actieve taken, leegt de timerwiel, join de werkdaden en vrijgave de driver pas als allerlaatste; late wake-ups komen alleen op een reeds gesloten signaal terecht.
- `no_std` + `alloc` dubbel-spoor: het standaard `std`-feature levert systeemklok, blokkerende threadpool en stdlib-foutconversie; met standaardfeatures uitgeschakeld compileren de schikkingskern, het tijdwiel en de ticket-inbox volledig; lokale status wordt gedragen door een uniform slot-interface; bare-metal platforms kunnen via `register_bare_tls_hook` een callback registreren met "huidige kern-ID + per-kern slot-pointer"; bij ontbreken van registratie valt terug op de ingebouwde statische slot van kern 0.

## Bestandsstructuur

- `src/lib.rs`: pakketniveauterugblik en export van openbare interfaces.
- `src/task/`: taakheaders, biased reference counting, state machines en ruwe taakhandles.
- `src/slab.rs`: per-core taakslotcaches per grootteklasse, 16 KiB-paginablokken en recycling op paginaniveau.
- `src/tls.rs`: uniforme slots voor core-lokale status, host-thread-lokale slots en callbacks voor bare-metal slots.
- `src/cold_mutex.rs`: mutex voor koude paden: een host-`Mutex` of een bare-metal single-byte spinlock.
- `src/portable.rs`: panic-convergentie, beëindiging bij reference-count-overflow en terugval via yield.
- `src/waker.rs`: dual-path wake-up tables, geleende wakers en cross-core ticket-inboxes.
- `src/queue/`: ready ring, overflow linked list, collaboratief budget en core-context.
- `src/sched/`: Tijdsloten met collaboratieve pre-emptie en gewogen eerlijke wachtrijen (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Tijdwielen, slaap- en time-outprimitieven, periodieke timers, ter plaatse herlaadbare `TimerSlot`, een 1 Hz-terugwiningshook (`ReclaimSlot`) en een hook na ontwaken.
- `src/blocking.rs`: blokkerende thread pool die on-demand wordt aangemaakt en bij idle-stand afsluit (alleen `std`).
- `src/blocking_job.rs`: Eenheid voor type-erasure van blokkerende taken, een slot voor een enkel resultaat en `BlockingHandle` (alleen `std`).
- `src/stack.rs`: Berekening van de ondergrens van de stack voor werknemerthreads (`worker_stack_byte`, alleen `std`).
- `src/exec/`: executor-lus, systeemklok en afsluitingsvolgorde.
- `src/step.rs`: Een niet-blokkerende brug voor stapsgewijze aansturing vanuit de host-eventloop (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` met randgestuurde slaap in drie toestanden en `TaskWakeRef`, een direct ontwaakhendel zonder atomische operaties.
- `src/ui_wake.rs`: `UiWakeBridge`, een host-UI-ontwaakbrug die randen over threads heen samenvoegt.
- `src/join.rs`: taak-joinhandles en resultaatuitbreidingen.
- `src/comb.rs`: zero-allocation `join`, `try_join`, `select` en `Either`.
- `src/error.rs`: redenen voor taakfalen.
- `examples/exec_loop.rs`: volledige demonstratie: afgeleide taken, yield, timing, blokkering en opruimen bij afsluiting.

## Gebruik en interface

```rust
//! Stuur een `Executor` aan op een deterministische mock-backend: taken afleiden,
//! coöperatief opgeven, wachten op sleep, interval en timeout, een
//! blokkerende closure uitladen, een 1 Hz-reclaim hook koppelen, en demonstreren dat
//! achtergrondaak geannuleerd wordt bij destructie van de executor.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Telt het aantal ontvangen herstel-slagen.
struct TickHook {
  /// Aantal ontvangen slagen.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Zet een vlag wanneer de future die dit houdt wordt verworpen.
struct DropProbe {
  /// De vlag die met de hoofddraad wordt gedeeld.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// De gedemonstreerde verzamelde waarde.
struct Summary {
  /// De output van de afgeleide taak, te lezen via `JoinResultExt`.
  joined: u32,
  /// De taakoutput afgeleid via de vrije ingang.
  nested: u32,
  /// De output van de uitgeladen blokkerende closure.
  offloaded: u32,
  /// Aantal herstel-slagen ontvangen tijdens het slapen van de root-future.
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
    // De afgeleide taak geeft drie keer op vóórdat hij een waarde produceert.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // De vrije ingang wijst naar de context waarin deze thread is binnengekomen.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // De blokkerende closure draait buiten de kern en rapporteert het resultaat via de loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eén slag per periode, geleverd door hetzelfde 4 KB-tijdwiel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // De innerlijke sleep overschrijdt de deadline, dus de race time-outt als eerste.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // De geannuleerde taak rapporteert annulering in plaats van een returnwaarde.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Na de mock-klok één interval is gepasseerd, triggert de 1 Hz-hook.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // De achtergrondaak parkt hier; de executor verwerpen annuleert hem.
    // De probe wordt door de future gevangen, dus een ongepolste taak verwerpt hem toch.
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

Zie `examples/exec_loop.rs` voor een volledige demonstratie, uitgevoerd op de deterministische testbackend.

## Interface

### Executor

`Executor<D, C = SystemClock>` is onder `std` standaard gekoppeld aan de systeemklok en combineert een core-context met een driver; op bare metal (`not(feature = "std")`) is er geen systeemklok, dus moet `Executor<D, C>` expliciet een kloktype opgeven. Eén generieke implementatie dekt beide bouwvarianten, en de volgorde van de lus en afsluiting hoeft slechts één keer te worden geschreven.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Construeren respectievelijk met de systeemklok (standaard of met opgegeven tick-interval), de eigen klok van de driver of een willekeurige klok; `new` en `with_tick_ns` zijn alleen beschikbaar onder `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Haal de driver, core-context, lokale ontwaakhendel op, ga de context binnen, of haal de `CoreState`-randgestuurde slaphoming van de betreffende core op.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Start taken in de standaardgroep of een opgegeven `SchedGroup`, en stel het schedulinggroepaandeel in of lees dit af.
- `spawn_blocking`, `set_blocking_cfg`: Dien een blokkerende closure in en stel de configuratie ervan in vóórdat de pool wordt aangemaakt; beide bestaan alleen onder `std`.
- `set_poll_budget`、`poll_budget`、`set_backoff_from_profile`: Installeer of lees de pollingbudgetten; `PollBudget` omvat een budget voor collaboratieve taken en een voor busy polling in user space. `from_mode` mapt `PollMode::BusyPoll` op een spinvenster dat `MAX_BUSY_POLL_US` (50 µs) niet overschrijdt; voor overige wachtpatronen blijft het interruptbudget behouden. `set_backoff_from_profile` schrijft de spin- en yielddiepte uit het hardwareprofiel naar de globale backoff-configuratie.
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`: Voeg 1 Hz-reclaim-hooks of wake-up-callbacks (die na terugkeer van een blokkerende wachtoperatie worden getriggerd) toe of verwijder ze.
- `set_ui_wake`、`clear_ui_wake`: Installeer of verwijder `UiWakeBridge`, die bij een remote wake-up het UI-eventloop van de host consolideert en aan het begin van elke `poll_step` automatisch de edge-latch opnieuw installeert.
- `block_on`: stuurt de root-future aan. Per ronde wordt eerst de inter-kern ticket-queue geleegd, het tijdwiel en herstel-slag geavanceerd, en één coöperatieve budgetronde uitgevoerd; de enkernal fast-path springt direct naar de volgende ronde als de lokale queue, afwachtende tickets of de root-wake-up nog werk hebben; alleen als alle drie leeg zijn, wordt er gewacht. Zonder timer en als `has_dirty_reclaim()` van de driver false is, wordt `None` doorggegeven voor onbeperkt blokkeren; anders wordt er een beperkte wacht uitgevoerd op de dichtstbijzijnde deadline. De lokale lege-queue check leest alleen de lengteteller en scant de ready-ring niet. Een ronde waarin het tijdwiel geen deadline, geen reclaim hook en de driver niet dirty is, slaat het klok-lezen over; de reading blijft staan op de laatste geavanceerde positie. Daarna gekoppelde relatieve deadlines en periodieke slagen vernieuwen eerst die reading via de klok, waarna ze geresolveerd worden naar absolute tijd. Herinnering binnen een eigen gedreven future resulteert direct in een fout.
- `poll_step`: Voert op een niet-blokkerende manier een ronde lokale budget uit; het oogsten van I/O gebruikt strikt `Duration::ZERO` en blokkeert de aanroepende thread niet. Geeft `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` terug, zodat het UI-eventloop van de host de volgende planning kan regelen.
- Implementeert `Clock` en `LocalSpawn`; de destructor sluit in vaste volgorde de signalen, annuleert taken, join de werkdaden en vrijgave de driver.

`SystemClock` heeft `Instant` als oorsprong, leest monotone nanoseconden, en exclusief systeem-slaaptijd; alleen beschikbaar onder `std`. Op bare-metal levert de aanroeper eigen `Clock` via `with_clock`.

### Kerncontext en taken

`CoreContext` bevat de ready-wachtrij, de actieve-takentabel, de timerwiel, de cross-core ticket inbox en de blocking pool.

- `new`, `with_now_ns`: aanmaken vanuit nul of een gegeven leeswaarde.
- `enter`: Gaat de context in totdat `CoreGuard` wordt gedeconstrueerd; `spawn` en `spawn_in` starten taken in de standaardgroep of een opgegeven groep; `set_group_share` en `group_share` lezen of schrijven het groepsaandeel.
- `drive_budget`, `drive_until_idle`, `drain_remote`: een coöperatief budget uitvoeren, draaien tot inactiviteit, of alleen externe tickets verwerken.
- `advance_time`、`now_ns`、`now_ms`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`: Verschuif en raadpleeg de tijdlijn; `next_deadline_ns` leest de cache die bij elke mounting, unmounting en tijdsverschuiving wordt bijgewerkt; de query zelf leent niet van het timer-wiel.
- `next_slab_reclaim_ns`: Geeft de volgende 1 Hz-tik voor het vrijgeven van inactieve taaksleuven terug, maar alleen als er gecachte blokken zijn; als de waarde reeds `u64::MAX` bereikt en een extra tik tot een overflow leidt, wordt `None` teruggegeven.
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`; `wall_clock_us`、`wall_clock_ms`、`set_wall_clock_us`、`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` bestaan alleen onder `std`.

De ready queue wordt aangestuurd door `CoreContext::drive_budget` en `has_queued`. `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` en `clear` zijn interne layoutdetails van de crate. `drive_budget` geeft `DriveStat { polled, has_more }` terug. `COOP_BUDGET` is het openbare collaboratieve budget; ringcapaciteit, LIFO opeenvolgend-haal limiet en vaste vorm zijn allemaal interne layoutconstanten van de crate en hebben geen externe benaming.

- Vrije entry points: `spawn_local`、`try_spawn_local`、`spawn_local_in`、`try_spawn_local_in`、`sched_group`、`set_group_share`、`try_set_group_share`、`group_share`、`try_group_share` starten taken en raadplegen of passen groepsaandelen aan binnen de huidige context.
- Samenwerking door op te geven en te pre-empten: `yield_now` geeft `YieldNow` terug, geeft één keer de CPU op en laat de herordening over aan de FIFO-kant; `maybe_yield` geeft `MaybeYield` terug en geeft alleen de CPU op wanneer de tijdquantum is verstreken; `need_preempt`, `preempt_slice_ns` en `set_preempt_slice_ns` lezen en configureren de coöperatieve tijdquantum per core (standaard `DEFAULT_PREEMPT_SLICE_NS`).
- Gewogen schedulinggroepen: `SchedGroup` (met `DEFAULT`, `from_raw`, `as_u8` en `index`) identificeert een groepsnummer, met een bovengrens van `MAX_SCHED_GROUP` en een standaardgewicht van `DEFAULT_SHARE`.
- Combinatoren zonder allocatie: `join`, `try_join`, `select` en `Either` voeren op de stack van de aanroeper een vaste hoeveelheid gelijktijdige polling of races uit.
- Taakhandles: `RawTask` biedt taakniveau-scheduling, annulering, wekken en koppelen; `TaskSched` is het schedulingcontract dat een taak met zich meedraagt; `TaskHdr` is een taakheader van een vaste 56 bytes; `current_owner_id` geeft het eigenaarsnummer van de huidige thread terug.

De join-taak die wacht op `JoinHandle<T>` wordt bij voltooiingsnotificatie op de FIFO-kant geplaatst in plaats van in de meest recente wake-up-slot: een net voltooide gelijke taak eindigt doorgaans in dezelfde ronde; de joiner eerst laten draaien blokkeert hem alleen opnieuw. `JoinHandle<T>` implementeert `Future<Output = ExecResult<T>>`; onder `std` is dit alias `io::Result<T>`, op bare-metal een allocatie-onafhankelijke `hio_trait::IoResult<T>`; biedt `is_finished`, `cancel`, `detach` en `abort`. `JoinResultExt` levert op het resultaat `exec_error`, `is_cancelled`, `is_panicked` en `unwrap_or_cancel`, zodat annulering en paniek apart afgehandeld kunnen worden.

### Timering

`TimerWheel` is een vier-niveau bitmap-tijdswiel. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` en `next_deadline_ns` dekken reserveren, annuleren, vooruitschuiven en opvragen. `SLOT_CNT` en `WHEEL_SPAN` zijn interne layoutconstanten van de crate. `NS_PER_TICK` is de openbare standaardtick, en `NS_PER_TICK_NZ` is de `NonZeroU64`-vorm die door tick-constructors wordt gebruikt. `tick_ns` en `span_ns` rapporteren respectievelijk de actieve tick-instelling en de maximaal representeerbare duur. `WHEEL_SPAN` wordt altijd in ticks geteld (2²⁴ ticks), dus `span_ns = WHEEL_SPAN × tick_ns`: bij de standaardinstelling van 1 ms is dit ca. 4,7 uur, bij 250 µs ca. 70 minuten, bij 125 µs ca. 35 minuten.

`sleep` en `sleep_until` geven `Sleep` terug met een ingebedde `TimerNode`, zonder geheugen te alloceren; de node wordt bij de eerste polling ter plekke geïnitialiseerd, waardoor de binnenste future al klaar is. `Timeout` dat nooit wordt gepolled, schrijft alleen de eindtijdbeschrijving en bouwt geen node; `node` geeft vóór de eerste polling `None` terug. `timeout` en `timeout_at` geven `Timeout<F>` terug, waarbij een timeout wordt gerapporteerd als `Elapsed`; `interval` geeft `Interval` terug en `tick` gaat periodiek verder en slaat gemiste ticks over. `Deadline` accepteert een `Instant` (alleen `std`) of een waarde in nanoseconden. `TimerSlot` is een herbruikbare timer-slot die ter plekke herhaaldelijk kan worden `arm`ed, `arm_after`ed, `rearm`ed, `rearm_after`ed, `disarm`ed en `poll_elapsed`ed; opnieuw laden op dezelfde eindtijd is een no-op.

`now_ns`, `now_ms`, `try_now_ns` en `try_now_ms` lezen de monotone klok op het moment dat de context wordt betreden; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` en `try_set_wall_clock_us` (alleen `std`) lezen en schrijven de lui gekalibreerde Unix-wallclock.

`register_reclaim`, `try_register_reclaim` en `unregister_reclaim` beheren de 1 Hz-reclaimhooks die in de context worden geregistreerd, met een periode van `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporteert het aantal geactiveerde knooppunten en het aantal uitgevoerde hooks tijdens één tijdsstap. `ReclaimId` registreert de eigenaarscontext en de met generaties gemerkte slotsleutel, en is `!Send`; `ReclaimSlot` beheert in de hoststructuur via RAII idempotente registratie en deregistratie bij destructie. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` en `WakeHookId` beheren lage-overheadcallbacks die onmiddellijk na terugkeer uit de kernelblokkade worden uitgevoerd.

`WeakReclaim<T>` demoot `Rc<T>` naar een zwakke referentie en registreert deze; het reclaimritme verlengt de levensduur van de eigenaar niet: elke tik probeert slechts éénmalig op te waarderen, wanneer de eigenaar is vrijgegeven is het een no-op, `is_alive` en `has_reclaim` retourneren beide `false`, waarna de idle-lus eindeloos in rust blijft. `new` verpakt de eigenaar, `is_alive` controleert de levensvatbaarheid rechtstreeks.

Nadat de klok is doorgevoerd tot `u64::MAX`, bestaat er geen volgende tik: een opvraag van de reclaim-deadline levert `None` op, en triggers worden eveneens als zonder deadline behandeld; de lus draait niet in een nul-timeout en de hooks worden niet per ronde herhaald uitgevoerd.

### Blocking pool

De blokkerende pool staat volledig onder het `std`-feature. `BlockingPool` creëert de eerste worker-thread pas bij de eerste `spawn`; threads die langer dan `idle_timeout` inactief zijn, sluiten zichzelf.

- `new(cfg)`, `with_wake(cfg, wake)`: maakt een pool aan volgens de configuratie; de laatste voegt een lus-wekkerbron toe.
- `spawn`: een closure indienen en een `BlockingHandle<R>` retourneren.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: tellingen observeren of de pool afsluiten.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standaardlimiet `DEFAULT_MAX_THREAD`, standaard inactiviteitstijd `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` is een hook die elke werkthread één keer uitvoert vóór de eerste taak, standaard een no-op; het platform kan deze gebruiken om binding aan energie-efficiënte cores of achtergrond-QoS in te stellen.
- `BlockingHandle` implementeert `Future<Output = io::Result<R>>` en biedt `is_finished`, `cancel` en `abort`; de handle laten vallen annuleert de taak.
- `spawn_blocking`, `try_spawn_blocking` en `worker_stack_byte`: dienen een closure in bij de momenteel betreden context, of berekenen de ondergrens van de werkthread-stack (minimaal 8 MiB, reageert op `RUST_MIN_STACK`).

### Cross-core wake-up en fouten

- `WakeDrainQueue` en `WakeReturn`: `WakeDrainQueue` is de ticket-inbox aan de eigenaar-threadkant, en `set_remote_wake` installeert een herhaalbare wake-bron; `WakeReturn` is de producer-handle die aan de externe thread wordt overhandigd. Tickets tussen cores worden rechtstreeks op de inbox-pointer van het taakrecord geplaatst, zonder via een register te gaan of vergrendelingen te gebruiken; de inbox wordt per generatie hergebruikt, tickets met een afwijkende generatie worden ongewijzigd teruggestuurd naar de verzender, en bij vernietiging van de context keren ze terug naar de herbruikbare pool binnen het proces.
- `CoreState` en `TaskWakeRef`: `CoreState` encapsuleert de cross-thread slaap-randgevalsturing en exporteert de vier statusconstanten `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` en `CORE_PENDING`; `TaskWakeRef` is een 8-byte zero-atomic direct wake-up-handle, waarbij constructie, wake-up en vrijgave in de eigenaarstread allemaal zero-atomic zijn.
- `UiWakeBridge`: bundelt cross-thread wake-upsignalen rond de platformspecifieke `UiWakeAdapter` en biedt `new`, `adapter`, `is_armed` en `rearm_latch`.
- `BareCoreTlsSlot` en `register_bare_tls_hook`: alleen beschikbaar onder `not(feature = "std")`, gebruikt op bare-metalplatforms om per-kern statische slots en callbacks te publiceren.
- `ExecError`：onderscheidt tussen taakannulering, taakpaniek, ontbrekende executor en reeds gesloten executor; onder `std` wordt dit omgezet naar `std::io::Error`, op bare metal naar `hio_trait::IoError`, waarbij de specifieke oorzaak wordt gecodeerd in het veld voor de oorspronkelijke systeemcode, zodat `JoinResultExt` nog steeds onderscheid kan maken tussen annulering en paniek. `TaskWakeRef` behoudt een 8-byte, nul-atomische handle, en `TaskHdr` behoudt 56 bytes; beide worden via `assert_size!` tijdens het compileren vastgezet.

## Details van de prestatietest

${ ./bench/detail.md }
