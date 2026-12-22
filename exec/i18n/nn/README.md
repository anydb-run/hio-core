# hio_exec

Schedulingkjerne for enkjerner i hio. Ein operativsystemtråd eiger eksklussivt ein utføringsskjern; oppgåver, klar-kø, tidsrulle og blokkeringspool høyrer alle til den tråden. Hot path for scheduling er låsfrï og sender ikkje atomære instruksjonar.

Det gjev øvringa tre ting: opprette og vekje oppgåver, vekje oppgåver ved utsetjingstid, og overlate blokkeringskall til trådar utanfor kjernen. Fullføringshendingar sendast frå drivaren til kalleren, slik at den same kjernen kan køyre både på ekte platformdrivarar og på ein deterministisk test-backend i rein minne.

## Prestasjonstesting

${ ./bench.md }

## Hovudpremiar

- Biasert referanseteljing: 56-bytes oppgåvehovud brukar vanleg teljing i eigartråden; berre tverrkjernen klonde vekjarar går via fjernteljing. Lokal vekking, kloning og frigjering er alle vanlege les- og skriveoperasjonar.
- Paginerte oppgåveslote: fem storleiksclassar (128–2048 byte) blir kutta ut frå 16 KiB-sider med 16-bytes-alignement. Kvar skjern holder ein kache av ledige blokkar. Hot path for avledning og fullføring sender ikkje atomære instruksjonar, og adressa er konstant medan oppgåven lever. Når heile sida med blokkar blir sendt tilbake, overlats sida direkte til den globale allokeringstjenaren. Storleiksclassar som ikkje blir brukte i eint 1 Hz-tak får òg dei cachede blokkane sine sendt tilbake til sida, slik at ledige skjernar ikkje held på minne i lang tid. Futurer som krev meir enn 16 bytes alignement fell tilbake til separat heapallokering.
- Nul-atomar rot-vakning: vakningstjeneren til rot-future i `block_on` legg referanseantall og vakningsbit i vanlege fel i eigartråden. Lokal vakning, kloning og frigjeving sender ikkje atomære instruksjonar. Berre vakningstjenarar som blir klonde til andre tråd oppgraderast til sterke referansar og varslar loopa via atomære felt. Tverskjerns vakningar blir sendte via eit låsfrït hok-slot og låsar ikkje lenger for kvar vakning. Ved stengingsignal ventar ein først på at pågåande tverskjerns signal skal kome ut, før ein konverterer dei verjande lokale referansane til sterke referanseantall. Seint komne vakningstjenarar blir innsamla av den siste tråden som frigjev dei.
- Eint-gang-inngangsloop: køyraren gjer berre eitt kontekst-inngang per runde. Vakningsbillettar, tidsframdrift og oppgåvekøyring delar same innstillingstilstand. I rundar utan timerar blir klocka lat-sampla kvar 64. runde for innsamling, og ledige eller reinte lokale loopar kallar ikkje lenger klocka kvar runde.
- Fjern-tråkk-styrdd adaptiv spinn: berre når ein reell tverskjerns billett har strøma tilbake, eller rot-future observerer ein fjern vakning, blir opphaldsbudsjettet resetta til `SHORT_SPIN_CNT`. Kvar spinn som ikkje får arbeid halverast. Reine enkjernes I/O-loopar får dermed null spinn før kjernvent, og når ein fjern produsent sender ei burst fangar dei neste vakning som følgjer.
- Oppgåver held ikkje referansar: oppgåver avledde via kjernkonteksten registrerer berre kontekstnummer, innboks-punktør og generasjon. Generering og frigjeving krev kvar sin referanseantals-eining mindre. Tverskjerns billettar fall direkte i innboksen utan å skanne den globale registertabellen. Innboksen blir gjenbruken per generasjon; utgå ende billettar blir sende tilbake til avsenderen, slik at seint komne vakningstjenarar ikkje skriv i ny kontekst.
- Null-tildelings klare-kø: Ein 2 KB fast ring bor i L1-cache, pluss ein nyleg vekka slot og ein invaderande overskotkjede som gjenbrukar oppgåvehovudfelt. Etter at høgdepunktet har lagt seg, kjem køa tilbake til fast fotavtrykk.
- Konstanttids-timer: firenivåa 64-slot-bitmap-tidshjul opptek 4 KB i alt; neste utsetjing vert rekna ut i eitt slagg ved bitmaprotasjon og telling av avsluttande nullar, alle tomme slotar vert hoppa over; det finst òg eit sjølvstende `TimerSlot` som kan lastast inn på staden og avlastast. `with_tick_ns` kan endre skalamerket til 250 µs eller 500 µs, firenivåa 64-slot-layoutet og 4 KB-oppnemekket er uendra, den representerbare heilrundvarigheita minkar med skalamerket; under-skala-utsetjingar går gjennom den nøyaktige nanosekund-vegen, og når dei enno ikkje er komne vert lenkelista uendra, ved kryssnivå-kaskader vert heile den utsette lenkelista nyfordeild i partiar, FIFO vert handhaldt i same slot. Partiaavlasting gjer berre ei omrekning etter at det noverande minimumet er fjerna, for å unngå ein-til-ein-omskanning.
- Laue veggklokke- og oppvakningshooks: `now_ns` / `now_ms` les den monotone klokka i cachen hos kvar kjernekøytør per runde, medan `wall_clock_us` / `wall_clock_ms` bruka lauv kalibrering for å halde bort frå hya `clock_gettime`-systemkall; `register_wake_hook` gjer det mogleg for koblingspuler eller tilstandsautomatar å registrera lågkostnads-kallbakar etter at kjernar vekjarar vender, organiserte per generasjon.
- Vekta grupperørsling: hjelpe-rørselgrupper vert valde etter minst skalert virtuell køytid; kvoter-konvertering bruka forreknade faste-tal-inversar, éin multiplisering-pluss-éin høgretøying rekkjer for avlesing utan heiltalsdivisjon; kvar poll vert rekna ut etter veggeklokke-skilnaden, éin avlesing har den kooperative slisset som øvre grense, tid som kjerne-trådar vert forstyrte av operativsystemet blir ikkje rekna inn i den forstyrte gruppa; sanntidspolling inni poll vert òg berre rekna som éin slett, fordi tråden allereie eiga heile kjernen, og blokkerande oppgåver bør overletast til blokkeringspulen; kjerner som aldri har brukt hjelpegrupper hoppar heilt over gjenver-tilbakestilling.
- Innsamling av ledige minne: 1 Hz-innsamlingshoken drivast fram saman med loopa. Slot-tabellar, bufferpoolar eller drivarar kan bruke dette til å sende tilbake ledige fysiske minne utan å krevje ein eigen tidssett oppgåve. Hoken lagrast i ein tettleiksslot-tabell med generasjon; avregistrering og livilivsjekking er begge konstant tid. Tak-snapshot gjenbrukar same buffer, og ved stabil køyring blir det ikkje allokert meir. Dei leiande storleiksclassane i oppgåveslott-tabellen heng òg på dette talet, og erst berre når det reellt finst cachede blokkar at neste innsamlingstid blir rekna med i opphaldsobergrensa.
- Lat-oppstart blokkeringspool: fyrste blokkerande oppgåve opprettar den første arbeidstråden; etter ledig-tidsgrense går tråden av seg sjølv. Skjernar utan blokkeringsfunksjonalitet får ingen gjenståande trådar. Resultatet blir sendt tilbake via ein låsfrï einverdig kanal; ventande part poller utan lås, og både opphald og pool-stenging blir oversette til tydelege feil.
- Ordna avslutting: Eksekveraren stengjer først rotvekkinga, deretter kansellerer aktive oppgåver, ryddar tidsromet, samanleggjer arbeidstrådar, og sluttar først då drivaren. Seint kommande vekkingar treffer berre allereie stengte signal.
- `no_std` + `alloc` dobbelspor: standard `std`-trekk gir systemklokke, blokkeringstrådpool og standardbibliotek-feilkonvertering. Med standardtrekk slått av samlest schedulingkjerne, tidsrulle og billettinnboks heilt. Lokal tilstand bærst no av eitt samla slot-gränseflate. Nakedplattformar kan bruke `register_bare_tls_hook` til å registrere eit «noverande-skjernnummer + skjern-slot-punktør»-kaltilbake; utan registrering fell ein tilbake til kjern 0 sin innebygde statiske slot.

## Fyllag

- `src/lib.rs`: pakkeoversikt og eksport av opne grensesnitt.
- `src/task/`: oppgåvehoder, skia referansteljing, tilstandsautomat og råe oppgåvehandtak.
- `src/slab.rs`: kjernespesifikk storleiksklasjering av oppgåveslotar, 16 KiB-sida-slitting og side-nivå-innsamling.
- `src/tls.rs`: felles slot for kjerne-lokale tilstand, vert-tread-lokale og bar-maskin-slot-kallbakar.
- `src/cold_mutex.rs`: kalde-veg-mutueksjon: vert `Mutex` eller bar-maskin eitt-bita spinnlås.
- `src/portable.rs`: panikk-konvergens, avslutning ved referanse-teljingsoverstyrt og yield-tilbakefall.
- `src/waker.rs`: dobbelt-veg-oppvakningstabell, låna oppvaknar og kryss-kjerne-billett-inngangsboks.
- `src/queue/`: klar-ring, overflow-lenklist, kooperativt budsjett og kjernekontekst.
- `src/sched/`: Tidsbasert samvirke, preempping og vektrettferdig kø (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Tidshjul, søvn- og timeout-primitive, periodisk timing, `TimerSlot` som kan monterast på nytt på staden, 1 Hz-terningkrok (`ReclaimSlot`) og oppvakningskrok.
- `src/blocking.rs`: blokkerande trådpool som opprettest etter behov og slutt ved gjenver (berre `std`).
- `src/blocking_job.rs`: Typeutvisingseining for blokkerande oppdrag, enkeltverdslot for resultat og `BlockingHandle` (berre `std`).
- `src/stack.rs`: Utrekning av botnen på arbeidsstakken for arbeidstrådar (`worker_stack_byte`, berre `std`).
- `src/exec/`: køytør-løype, systemklokke og stengje-sekvens.
- `src/step.rs`: Ikkje-blokkerande bro for eittstegsdrivning retta mot verts-arrangementsslyngje (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` med kantstyring for tresinnskjernsøvn og `TaskWakeRef`, ein oppvakningshandtak med direktekopling utan atomiske operasjonar.
- `src/ui_wake.rs`: `UiWakeBridge`, ein bro for oppvakning av verts-UI på tvers av trådar med kantfelleslåsing.
- `src/join.rs`: oppgåve-join-handtak og resultatutvidingar.
- `src/comb.rs`: nullopptaks-`join`, `try_join`, `select` og `Either`.
- `src/error.rs`: oppgåve-feilårsaker.
- `examples/exec_loop.rs`: full demonstrasjon: avleia oppgåver, yield, timer, blokkering og rydding ved stengje.

## Bruk og grenseflate

```rust
//! Drivar ein `Executor` på ein deterministisk mock-bakende: avleder oppgåver,
//! samarbeidsyield, ventar på sleep, interval og timeout, lastar av ein
//! blokkerande closure, monterer ein 1 Hz-innsamlingshok, og viser at
//! bakgrunnsoppgåver blir opphaldne.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Tel kor mange innsamlings-tak som er mottekne.
struct TickHook {
  /// Talet på mottekne tak.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Set ein flagg når future-en som held han blir forkasta.
struct DropProbe {
  /// Flagg delt med hovudtråden.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo-verdi som blir samlad.
struct Summary {
  /// Utdata frå avleidd oppgåve, lese via `JoinResultExt`.
  joined: u32,
  /// Utdata frå oppgåve avleidd via fridomsgate.
  nested: u32,
  /// Utdata frå avlasta blokkerande closure.
  offloaded: u32,
  /// Talet på innsamlings-tak mottekne medan rot-future-en sovar.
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
    // Avleidd oppgåve yelder tre gongar før ho produserer ei verdi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Fridomsgate peikar på konteksten denne tråden har gått inn i.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokkerande closure køyrast utanfor kjernen og rapporterer resultatet via loopa.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eitt tak per periode, tildelt av same 4 KB tidsrulle.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Indre sleep overstig fristen, difor tidmar rasen først.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Opphalden oppgåve rapporterer opphald i staden for retneverdi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Når simuleringsklokka går over ein intervall, blir 1 Hz-hoken utløyst.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Bakgrunnsoppgåve har stoppa her; forkasting av køyraren opphald han.
    // Probingen er fanget av future-en, difor vil oppgåver som ikkje er polla likevel forkaste ho.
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

Full demonstrasjon i `examples/exec_loop.rs`, køyrer på deterministisk test-backend.

## Grenseflate

### Eksekverar

`Executor<D, C = SystemClock>` er i `std` standardbundet til systemklokka og kombinerer ein kjernkontekst med ein drivar; i bare-metal utan `feature = "std"` finst det ingen systemklokke, så `Executor<D, C>` må uttrykkeleg oppgje klokketypen. Éin og same generiske implementasjon handterer begge byggjevariantane, og rekkjefølgja for slyngje og nedstenging skrivast berre éin gong.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: Konstruerer henholdsvis med systemklokka (standard eller med oppgjeven tidssteg), drivaren si eiga klokke eller ein vilkårleg klokke; `new` og `with_tick_ns` er berre tilgjengelege i `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: Hentar drivaren, kjernkonteksten, oppvakningshandtaket for slyngja, går inn i konteksten eller hentar `CoreState`-kantstyringa for søvn i den aktuelle kjernen.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Opprettar oppdrag i standardgruppa eller i ein oppgjeven `SchedGroup`, og stiller inn eller les andelen til køgruppa.
- `spawn_blocking`, `set_blocking_cfg`: Sender inn ein blokkerande closure og stiller inn konfigurasjonen før poolen blir oppretta; begge finst berre i `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Installerer eller les pollingsbudsjett; `PollBudget` er delt inn i samhandlingsbudsjett for oppgåver og busy-pollingsbudsjett i brukarrom, `from_mode` kartlegg `PollMode::BusyPoll` til eit spinnvindauge som ikkje overstig `MAX_BUSY_POLL_US` (50 µs), medan dei øvrig ventestrategiane held seg til avbrotssbudsjett; `set_backoff_from_profile` skriv spinn- og yielding-djupna frå maskinvareprofilen inn i den globale tilbaketrekkinga.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Legg til eller fjern 1 Hz-tilbakehentingshukar eller vekketilbakekall som blir utløyste etter at ei blokkert venting er returnert.
- `set_ui_wake`, `clear_ui_wake`: Installerer eller avinstallerer `UiWakeBridge`, som ved fjernvekking slår saman utløysinga med verts-UI-hendingsslynga og automatisk monterer kantlåsen på nytt ved starten av kvar `poll_step`.
- `block_on`: drivar rot-future-en. Kvar runde ryddar fyrst tverskjerns billettar, driv tidsrulle og innsamlings-tak fram, og køyrar eitt samarbeidsbudsjett. Enkjerneschnellveg går direkte til neste runde medan lokal kø, uhandte billettar eller rot-vakning framleis har arbeid; berre når alle tre er tomme ventar ein. Utan timer og når drivaren `has_dirty_reclaim()` er falsk, vert `None` sendt for uendeleg blokkering; elles ventar ein med grense med den næraste fristen. Sjekk av tom lokal kø les berre lengdeantall og skannar ikkje klar-ringen. Rundar utan frist, utan innsamlingshok og utan skitne drivar hoppar over å lesa klokka; avlesinga stannar der ho var sist gangen ho vart drivd fram. Relativa fristar og periodiske tak som blir montera etterpå oppdaterer fyrst avlesinga via klokka, før dei vert tolka som absolutt tid. Re-entrant inn i ein eigen drivande future gir umiddelbar feil.
- `poll_step`: Framskriver ein runde med lokalt budsjett utan blokkering; I/O-høysting bruker strengt `Duration::ZERO` og blokkerer ikkje den kallarande tråden; returnerer `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` som verts-UI-hendingsslyga brukar til å planleggje neste køringsordning.
- Implementerer `Clock` og `LocalSpawn`; øydelagging stengjer i fast rekkjefølgje signal, kansellerer oppgåver, samanleggjer arbeidstrådar og frigjer drivaren.

`SystemClock` bruker `Instant` som opphavspunkt; avlesingar er monotone nanosekund, eksklusivt system-somnes tid. Tilgjengeleg berre under `std`. På nakedplattformar sender kallar si eigen `Clock` via `with_clock`.

### Kjernekontekst og oppgåver

`CoreContext` inneheld klare-kø, aktive oppgåvetabell, tidsrom, tverrkjernelappmottaksboks og blokkeringspool.

- `new`, `with_now_ns`: opprette frå null eller gitt avlesing.
- `enter`: Går inn i konteksten fram til `CoreGuard` blir destruert; `spawn` og `spawn_in` opprettar oppgåver i standardgruppa eller ei angjeven gruppe; `set_group_share` og `group_share` les og skriv gruppeandelen.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eksekver ein samvisningsrune, køyre til inaktivt, eller berre handtere fjernte lappar.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Framdrift og spurning av tidslinja; `next_deadline_ns` les den bufra verdien som blir oppdatert ved kvar montering, fratakking og framdrift; sjølve spurninga låner ikkje tidshjulet.
- `next_slab_reclaim_ns`: Neste 1 Hz-takt for fri tilbakehenting av oppgåveplassar; returnerast berre når det finst bufra blokkar; når lesinga allereie er `u64::MAX` og ein ekstra takt ville føre til overflow, returnerast `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` finst berre under `std`.

Klar-kø vert driven av `CoreContext::drive_budget` og `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` og `clear` er layoutdetaljer innan i crate-en. `drive_budget` gjev att `DriveStat { polled, has_more }`. `COOP_BUDGET` er eit opne kooperativt budsjett; ringkapasitet, øvre grense for samanhengjande LIFO-henting og fast form er alle layoutkonstantar innan i crate-en, ikkje namngitte frå utanfor.

- Frie inngangspunkt: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` sender oppgåver i den inneværende konteksten og spyr ut eller justerer gruppevekta.
- Samarbeid om avkalling og preemptsjon: `yield_now` returnerer `YieldNow`, gir avkall éin gong og overlèt omlegginga til FIFO-sida; `maybe_yield` returnerer `MaybeYield` og gir berre avkall når tidsbiletet er brukt opp; `need_preempt`, `preempt_slice_ns` og `set_preempt_slice_ns` les og konfigurerer det samarbeidande tidsbiletet for kvar kjerne (standard `DEFAULT_PREEMPT_SLICE_NS`).
- Vekta scheduling-grupper: `SchedGroup` (med `DEFAULT`, `from_raw`, `as_u8` og `index`) identifiserer gruppenummeret, med øvre grense på `MAX_SCHED_GROUP` og standardvekt `DEFAULT_SHARE`.
- Nullallokerande kombinatorar: `join`, `try_join`, `select` og `Either` utfører samtidige rundar med faste operandtal på anroparstakken, anten som avstemming eller konkurranse.
- Oppdragshandtak: `RawTask` tilbyr oppdragsnivåplanlegging, avbrot, vekking og tilkopling; `TaskSched` er planleggjaravtalen som følgjer med oppdraget, `TaskHdr` er eit oppdragshode på faste 56 byte, og `current_owner_id` returnerer eigar-ID-en til den noverande tråden.

Møteoppgåver som ventar på `JoinHandle<T>` blir via fullføringsvarsel sett i FIFO-sida i staden for forrige vakningsslot: oppgåver på same nivå som nettopp er ferdige vil vanlegvis slutte i same runde; å køyre møtesida først vil berre få han til å blokke igjen. `JoinHandle<T>` implementerer `Future<Output = ExecResult<T>>`; under `std` er dette aliaset `io::Result<T>`, under naked er det allokering-uavhengig `hio_trait::IoResult<T>`. Tilbyr `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilber oppgåver på resultatet: `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, slik at opphald og panikk kan handsameras skilt.

### Tidssett

`TimerWheel` er eit firenivåa bitmap-tidshjul; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` og `next_deadline_ns` dekkjer montering, avmontering, framming og query; `SLOT_CNT` og `WHEEL_SPAN` er layoutkonstantar innan i crate-en, `NS_PER_TICK` er det opne standard skalamerket, `NS_PER_TICK_NZ` er `NonZeroU64`-forma som skalamerke-konstruktøren brukar; `tick_ns` og `span_ns` rapporterar skalamerket ved køyring og den lengste representerbare varigheita. `WHEEL_SPAN` tel alltid i skalamerk (2²⁴ slag), dermed `span_ns = WHEEL_SPAN × tick_ns`: standard 1 ms gjev om lag 4,7 timar, 250 µs om lag 70 minutt, 125 µs om lag 35 minutt.

`sleep` og `sleep_until` returnerer `Sleep` med ein innebygd `TimerNode` utan minneallokering; noden blir initialisert på staden ved fyrste rundar, så den indre fremtida er allereie klar. `Timeout`, som aldri blir rundar, skriv berre tidsfristen som ein skildring og byggjer ikkje opp ein node; `node` returnerer `None` før den fyrste rundar. `timeout` og `timeout_at` returnerer `Timeout<F>`, og ved overskriding rapporterer dei `Elapsed`; `interval` returnerer `Interval`, og `tick` flyttar fram med perioden og hoppar over opphopa taktar. `Deadline` tek imot `Instant` (berre `std`) eller eit nanosekundtal. `TimerSlot` er ein gjenbrukbar timerplass som kan `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` og `poll_elapsed` på staden; å laste om til same tidsfrist er ein tom operasjon.

`now_ns`, `now_ms`, `try_now_ns` og `try_now_ms` les den monotone klokka i den noverande konteksten; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` og `try_set_wall_clock_us` (berre `std`) les og skriv den latent kalibrerte Unix-veggklokka.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` handterer 1 Hz-gjeninnhendingstermelevar som blir køyrde når ein går inn i konteksten, med perioden `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer talet på utløyste nodar og køyrde termelevar under eitt framdriftssteg. `ReclaimId` registrerer eigarkonteksten og slottnøkkelen med generasjonstal, og er `!Send`; `ReclaimSlot` handterer idempotent registrering og avregistrering ved destruksjon i vertstrukturen gjennom RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` og `WakeHookId` handterer lågkostnadsanrop som blir køyrde straks kjernen kjem tilbake frå blokkering.

`WeakReclaim<T>` nedgraderer `Rc<T>` til svak referanse før registrering; innsamlingsrytmen forlengjer ikkje levetida til eigaren: kvar rytmeber serber berre éin oppgradering, og når eigaren er fralagt blir operasjonen tomlauk; både `is_alive` og `has_reclaim` returnerer `false`, og ledig-løype stoppa uendeleg på dette. `new` omsluttar eigaren, `is_alive` sjekkar levnad direkte.

Når klokka er framdriven til `u64::MAX` finst det ikkje noko neste takt: Spørsmål om gjeninnhendingstidsfrist returnerer `None`, og utløysing blir òg handsama som utan tidsfrist. Løkkene går ikkje tomme i ein null-oversk

### Blokkeringspool

Blokkeringspoolen ligg heilt under `std`-trekket. `BlockingPool` opprettar den første arbeidstråden først ved fyrste `spawn`. Trådar som har vore inaktive lengre enn `idle_timeout` går av seg sjølv.

- `new(cfg)`, `with_wake(cfg, wake)`: oppretter polet i samsvar med konfigureringa, sistnemnde med vedlagd oppvakningskjelde for løypa.
- `spawn`: innsende lukk og gje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observere teljingar eller stenge poolen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standardgrense `DEFAULT_MAX_THREAD`, standardtidsavbrot `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` er ein krok som køyrast éin gong for kvar arbeidstråd før den første oppgåva, standard er ingen operasjon, plattforma kan bruke han til å setje binding til energikjarnar eller bakgrunns-QoS.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>` og gjev `is_finished`, `cancel` og `abort`; å kaste handlet kansellerer oppgåva.
- `spawn_blocking`, `try_spawn_blocking` og `worker_stack_byte`: sende ein lukka til konteksten som går inn no, eller rekne ut stakkbotnen for arbeidstrådar (minst 8 MiB, respektterer `RUST_MIN_STACK`).

### Tverrkjernevekking og feil

- `WakeDrainQueue` og `WakeReturn`: `WakeDrainQueue` er billettposten på eigartrådsida, `set_remote_wake` installerer ein gjenteken vekjelkjelde; `WakeReturn` er produsenthandtaket som overleverast til den fjerne tråden. Billettar mellom kjarnar landar direkte på postpeikaren i oppgaveteiknet, utan noka registrertabell og utan lås; posten gjenbrukast etter generasjon, billettar med stridande generasjon sendast uendra tilbake til avsendaren, og ved øydeleggjing av kontek
- `CoreState` og `TaskWakeRef`: `CoreState` kapslar inn tverrtrådsleg svevnkantgating og eksporterer dei fire tilstandskonstantane `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` og `CORE_PENDING`; `TaskWakeRef` er eit 8 byte stort nullatomisk direktekopla vekkjehandtak som vert konstruert på eigartråden, og både vekking og frigjering er nullatomiske.
- `UiWakeBridge`: sameinar tverrtrådslege vekkjesignal rundt plattformas `UiWakeAdapter` og tilbyr `new`, `adapter`, `is_armed` og `rearm_latch`.
- `BareCoreTlsSlot` og `register_bare_tls_hook`: berre tilgjengelege under `not(feature = "std")`, og vert brukte på bare metal-plattformer til å publisere statiske per-kjerne-slottar og tilbakekall.
- `ExecError`：skilje mellom oppdragsavbrot, oppdragspanikk, manglande utførar og utførar som er stengd; under `std` konverterast han til `std::io::Error`, på bare metal til `hio_trait::IoError`, og den konkrete årsaka kodast i feltet for opphavleg systemkode, slik at `JoinResultExt` framleis kan skilje mellom avbrot og panikk. `TaskWakeRef` held fast på eit 8-byte nullatomisk handtak, og `TaskHdr` held fast på 56 byte; begge er fastlåste med `assert_size!` på kompileringstidspunktet.

## Prestasjonstesting i detalj

${ ./bench/detail.md }
