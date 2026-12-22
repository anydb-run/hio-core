# hio_exec

Jednojezgreni kernel za raspoređivanje hio-a. Nit operativnog sustava isključivo zauzima jedno izvršno jezgro; zadaci, spremni redovi, vremenski kotač i blokirajući bazen svi pripadaju toj niti. Vrući put raspoređivanja radi bez zaključavanja i bez atomarnih instrukcija.

Gornjim slojevima pruža tri stvari: stvaranje i buđenje zadataka, buđenje zadataka prema roku te delegiranje blokirajućih poziva niti izvan jezgre. Događaje završetka šalje upravljač pozivatelja, pa ista jezgra može raditi na stvarnim upravljačima platforme i na determinističkom testnom pozadinskom sloju u čistoj memoriji.

## Procjena performansi

${ ./bench.md }

## Ključne značajke

- Pomaknuto brojanje referenci: 56-byte zaglavlje zadatka u vlasničkoj niti koristi obično brojanje; samo međuprocesorski klonirane budilice koriste udaljeni brojač. Lokalno buđenje, kloniranje i oslobađanje su obična čitanja i pisanja.
- Paginirani task slab: pet razreda veličina (128–2048 B), poravnani na 16 B, isječeni iz 16 KiB stranica; svako jezgro kešira slobodne blokove, vrući put izvođenja i završavanja ne emitira atomarne instrukcije, adresa ostaje nepromijenjena tijekom trajanja zadatka; kada se svi blokovi cijele stranice vrate, stranica se izravno predaje globalnom alocatoru, a razred veličine koji tijekom jednog 1 Hz takta nije korišten također ispisuje keširane blokove natrag u stranicu, slobodna jezgra stoga ne zadržava memoriju dugo. Future zahtjev za poravnanje veći od 16 B povlači se na zasebno heap alociranje.
- Nultatomarno buđenje korijena: waker za korijenski future `block_on` čuva referentni broj i bit buđenja u običnom polju niti-vlasnika; lokalno buđenje, kloniranje i oslobađanje ne emitiraju atomarne instrukcije; samo wakeri klonirani u drugu nitu eskaliraju se u jake referencije i obavješćavaju petlju preko atomarnih polja. Međujezgro buđenje emitira se preko bezzaključnog hook-slota, više se ne zaključava za svako buđenje; pri signalu zatvaranja prvo se čeka izlaz in-flight međujezgro signala, zatim se preostale lokalne referencije preračunavaju u broj jakih referenci, a kasni wakeri preuzima zadnja nit koja ih oslobodi.
- Jednokratna ulazna petlja: izvršitelj po krugu obavlja samo jedan ulazak konteksta; buđene tikete, napredovanje vremena i pokretanje zadataka dijele isti ulazni stan; krug bez tajmera lenjo uzorkuje oporavni sat po 64-krugu takta, prazne ili čisto lokalne petlje više ne pozivaju sat svaki krug.
- Adaptivni spin pokretni udaljenim buđenjem: park budžet vraća se na `SHORT_SPIN_CNT` samo kada je tiketa zaista pritisnuta natrag međujezgro ili kada korijenski future primijeti udaljeno buđenje; svaki spin se prepolovi ako se posao nije dočekao. Čisto jednojezgreni I/O krugovi stoga imaju nula spin prije jezgrenog čekanja, a pri naglu udaljenog proizvođača opet hvataju sljedeće buđenje neposredno nakon.
- Zadatci ne drže referencije: zadaci izvedeni putem jezgrenog konteksta bilježe samo broj konteksta, pokazivač inboxa i generaciju; stvaranje i oslobađanje svaki štedi jednu referentnu operaciju; međujezgre tikete idu izravno u taj inbox, bez skeniranja globalnog registra. Inboxes se ponovno koriste po generaciji, istekle tikete vraćaju se pošiljatelju, pa kasni wakeri ne pišu u novi kontekst.
- Red spremnosti bez alokacija: 2 KB fiksni prsten ostaje u L1 kešu, uz najnovije buđeno mjesto i invazijsku prelivajuću povezanu listu koja ponovno koristi polja zaglavlja zadatka. Kada se vršni val povuče, red se vraća na fiksnu zauzetost.
- Vremensko planiranje s konstantnim vremenom: vremenski kotač s četiri razine i 64 utora bitovne mape zauzima ukupno 4 KB; sljedeći rok izračunava se jednokratnom rotacijom bitovne mape i brojanjem završnih nula, pri čemu se svi prazni utori preskaču; dodatno se pruža neovisni `TimerSlot` koji se može ponovno armirati na mjestu i otkazati. `with_tick_ns` može promijeniti interval na 250 µs ili 500 µs; raspored s četiri razine i 64 utora te zauzeće od 4 KB ostaju nepromijenjeni, a ukupno razdoblje koje se može prikazati jednim punim ciklusom skraćuje se s intervalom; rokovi s podintervalom koriste precizan nanosekundni brzi put, dok rok ne istekne povezana lista ostaje nepromijenjena, a pri prelasku razina cijela lista isteklih elemenata masovno se ponovno raspoređuje, pri čemu se unutar istog utora održava FIFO redoslijed. Masovno otkazivanje ponovno izračunava samo jednom nakon uklanjanja trenutne minimalne vrijednosti, izbjegavajući ponovnu pretragu po elementima.
- Lijen zidni sat i kuke nakon buđenja: `now_ns` / `now_ms` čitaju monotoni sat pohranjen u predmemoriji izvršitelja za svaku rundu, dok `wall_clock_us` / `wall_clock_ms` koriste lijenom kalibracijom kako bi izbjegli visokofrekventne sustavne pozive `clock_gettime`; `register_wake_hook` omogućuje bazama veza ili stanima da po generacijama registriraju nisko troškovne povratne funkcije nakon povratka iz buđenja jezgre.
- Ponderirano raspoređivanje po skupinama: pomoćne skupine raspoređivanja biraju najbolji element na temelju najmanjeg skaliranog virtualnog vremena izvršavanja; pretvorba udjela zamijenjena je unaprijed izračunatim recipročnim vrijednostima s fiksnim zarezom, pa za obračun jedva jedno množenje s akumulacijom i jedno pomakanje udesno, bez cjelobrojnog dijeljenja. Svako ispitivanje obračunava se prema razlici zidnog sata, a obračun za jednu operaciju ograničen je suradničkim presjekom; vrijeme tijekom kojeg je niz jezgre preotet od strane operacijskog sustava ne ubraja se u preotetu skupinu. Stvarno blokiranje unutar `poll` također se obračunava kao samo jedan presjek, jer taj niz već isključivo zauzima cijelu jezgru, a blokirani bi zadati ionako trebali pripadati bazi blokiranja. Jezgre koje nikada ne koriste pomoćne skupine potpuno preskaču resetiranje praznog stanja.
- Oporavak slobodne memorije: 1 Hz oporavni hook napreduje uz petlju; tablice slotova, buffer bazen ili driveri time mogu vratiti slobodnu fizičku memoriju, bez posvećenog tajmer zadatka; hook se čuva u gustoj tablici slotova s generacijama, odjava i provjera aktivnosti konstantnog su vremena, snapshot takta reuse isti buffer, u stabilnom radu više se ne alocira; slobodni razred veličina tablice za zadatke također je vezan uz ovaj takt, i tek kad postoje keširani blokovi sljedeće vrijeme oporavka ubraja se u gornju granicu parkiranja.
- Kašnjeni start blokirajućeg bazena: prvi blokirajući zadatak stvara worker nit; nakon isteka praznog timeouta nit se sama prekida; jezgre koje nisu koristile blokirajuću mogućnost ne ostavljaju ostale niti; rezultat se vraća putem bezzaključnog kanala s jednom vrijednošću, čekajući se opituje bez zaključavanja, a otkazivanje i zatvaranje bazena oba se prevode u eksplicitne greške.
- Redovito gašenje: Izvršitelj prvo zatvara korenski signal buđenja, zatim poništava aktivne zadatke, isprazni vremensku točku, usklađuje radne niti i na kraju oslobađa upravljača. Kašnjeni signali buđenja pogodit će samo zatvoreni signal.
- `no_std` + `alloc` dvokolnička: zadani `std` feature osigurava sustavski sat, blokirajući bazen niti i konverziju grešaka standardne biblioteke; nakon isključivanja zadanih featurea, kernel raspoređivanja, vremenski kotač i tiketa-inbox se u potpunosti kompiliraju, lokalni stan nosi jedinstveno sučelje za slotove, bare-metal platforme mogu `register_bare_tls_hook`-om registrirati callback "broj trenutne jezgre + pokazivač po-jezgre slota", a pri nedostupnosti callbacka vraća se na ugrađeni statički slot jezgre 0.

## Raspored datoteka

- `src/lib.rs`: pregled na razini paketa i izvoz javnih sučelja.
- `src/task/`: zaglavlja zadataka, pristrano brojanje referenci, stanje i izvorne ručke zadataka.
- `src/slab.rs`: predmemorije utora za zadatke po razini veličine na svakoj jezgri, dijeljenje na blokove od 16 KiB i recikliranje na razini stranica.
- `src/tls.rs`: jedinstveni utori za stanja lokalna jezgri, lokalne varijable hostiranih niti i povratne funkcije za utore u surovom okruženju.
- `src/cold_mutex.rs`: uzajamno isključivanje za hladne putanje: hostirani `Mutex` ili samospirajući bravi od jednog bajta u surovom okruženju.
- `src/portable.rs`: stabilizacija u panici, prekid zbog prekoračenja brojanja referenci i povlačenje radi ustupanja.
- `src/waker.rs`: tabele buđenja s dva putova, posuđeni buditelji i sandučići za međujezgrene žetone.
- `src/queue/`: krug spremnih zadataka, povezane liste za prelijevanje, suradnički budžet i konteksti jezgri.
- Vremenski isjeći za kooperativno prekidanje s ponderiranim redovima pravedne raspodjele (`SchedGroup`, `maybe_yield`, `need_preempt`).
- Vremenski kotač, primitivi za spavanje i vremenski rokovi, periodično zakazivanje, `TimerSlot` koji se može ponovno učitati na licu mjesta, kuka za povrat s frekvencijom 1 Hz (`ReclaimSlot`) te kuke nakon buđenja.
- `src/blocking.rs`: blokirana baza niti koja se stvara po potrebi i napušta kada je prazna (samo `std`).
- `src/blocking_job.rs`: jedinica za brisanje tipa blokiranih zadataka, utor s jednom vrijednošću rezultata i `BlockingHandle` (samo `std`).
- Izračunavanje donje granice steka radnih niti (`worker_stack_byte`, samo `std`).
- `src/exec/`: ciklusi izvršitelja, sustavni sat i redoslijed gašenja.
- Neprekidni most za upravljanje jednim korakom, prilagođen domaćem ciklusu događaja (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: trostanjno upravljanje rubnim prijelazima spavanja jezgre `CoreState` i rukovatelj buđenja s izravnim povezivanjem bez atomskih operacija `TaskWakeRef`.
- `src/ui_wake.rs`: most za buđenje domaćeg korisničkog sučelja s međuniskim spajanjem rubnih prijelaza `UiWakeBridge`.
- `src/join.rs`: ručke za povezivanje zadataka i proširenja rezultata.
- `src/comb.rs`: `join`, `try_join`, `select` i `Either` bez dodjele memorije.
- `src/error.rs`: razlozi neuspjeha zadataka.
- `examples/exec_loop.rs`: cjelovita demonstracija: izvedeni zadaci, ustupanje, vremensko planiranje, blokiranje i čišćenje pri gašenju.

## Uporaba i sučelja

```rust
//! Vodi `Executor` na determinističkom mock backendu: izvođenje zadataka,
//! kooperativni yield, čekanje sleep, interval i timeout, offload jednog
//! blokirajućeg closure-a, priključivanje 1 Hz oporavnog hooka, te demo destrukcije izvršitelja
//! kojom se poništava pozadinski zadatak.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Brojanje primljenih oporavnih tickova.
struct TickHook {
  /// Broj primljenih tickova.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Postavlja flag kada se future koji ga drži odloži.
struct DropProbe {
  /// Flag podijeljen s glavnom niti.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo prikupljena vrijednost.
struct Summary {
  /// Izlazni podatak izvedenog zadatka, čitan putem `JoinResultExt`.
  joined: u32,
  /// Izlazni podatak zadatka izvedenog putem free entry pointa.
  nested: u32,
  /// Izlazni podatak offloaded blokirajućeg closure-a.
  offloaded: u32,
  /// Broj oporavnih tickova primljenih tijekom spavanja korijenskog futurea.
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
    // Izvedeni zadatak tri puta yielda prije nego proizvede vrijednost.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry point ukazuje na kontekst u koji ulazi ova nit.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokirajući closure radi izvan jezgre, a rezultat se vraća putem petlje.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Po jedan tick po ciklusu, osiguran od strane istog 4 KB vremenskog kotača.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Unutarnji sleep prelazi deadline, pa race prvo istekne.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Poništene zadatke izvještavaju otkazivanje umjesto povratne vrijednosti.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nakon što mock sat prijeđe jedan interval, 1 Hz hook se aktivira.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Pozadinski zadatak parkira ovdje; otpuštanje izvršitelja ga poništava.
    // Probe hvata future, pa čak i ne-opitovani zadatak ga odloži.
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

Za potpuni demo pogledajte `examples/exec_loop.rs`, pokreće se na determinističkom testnom pozadinskom sloju.

## Sučelja

### Izvršitelj

U okruženju `std`, `Executor<D, C = SystemClock>` zadano je povezan s sistemskim satom i spaja kontekst jedne jezgre s pokretačem. U golom okruženju `not(feature = "std")` nema sistemskog sata, pa `Executor<D, C>` mora eksplicitno navesti tip sata. Jedna generička implementacija pokriva obje vrste izgradnje; redoslijed ciklusa i gašenja piše se samo jednom.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: konstruiraju instancu s sistemskim satom (zadanim ili s navedenom granularnošću koraka), satom samog pokretača ili proizvoljnim satom; `new` i `with_tick_ns` dostupni su samo u `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: vraćaju pokretač, kontekst jezgre, rukovatelj buđenja ciklusa, ulaze u kontekst ili vraćaju `CoreState` trenutne jezgre s upravljanjem rubnim prijelazima spavanja.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: stvaraju zadatke u zadanoj grupi ili u navedenoj `SchedGroup` te postavljaju ili čitaju udio zakazivačke grupe.
- `spawn_blocking`, `set_blocking_cfg`: predaju blokirajući zatvoreni izraz i postavljaju njegovu konfiguraciju prije stvaranja skupa; oba postoje samo u `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: instaliraju ili čitaju budžet za upitivanje. `PollBudget` podijeljen je na budžet za kooperativne zadatke i budžet za zauzeto upitivanje u korisničkom načinu. `from_mode` preslikava `PollMode::BusyPoll` u prozor samokruženja koji ne prelazi `MAX_BUSY_POLL_US` (50 µs); ostale strategije čekanja zadržavaju budžet prekida. `set_backoff_from_profile` upisuje dubinu samokruženja i ustupanja resursa iz hardverskog profila u globalnu konfiguraciju povlačenja.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: dodaju ili uklanjaju kuku za povrat s frekvencijom 1 Hz ili povratnu funkciju buđenja koja se pokreće nakon povratka iz blokirnog čekanja.
- `set_ui_wake`, `clear_ui_wake`: instaliraju ili deinstaliraju `UiWakeBridge`, pri daljinskom buđenju spajano aktiviraju domaći ciklus događaja korisničkog sučelja, te na početku svakog `poll_step` automatski ponovno postavljaju rubni latches.
- `block_on`: vozi korijenski future. Svaki krug prvo isprazni međujezgre tikete, napreduje vremenski kotač i oporavni tick, izvrši jedan krug kooperativnog budžeta; single-core brza putanja izravno ulazi u sljedeći krug kada lokalna redovnica, izostale tikete ili korijensko buđenje još imaju posla, čeka se tek kada su sva tri prazna. Bez tajmera i kada driver `has_dirty_reclaim()` vrati false, ulazi `None` za beskonačno blokiranje, inače ograničeno čekanje do najbližeg deadline-a. Provjera praznog lokalnog redovnice čita samo duljinu brojača, bez skeniranja ready prstena. Krug vremenskog kotača bez deadlineova, bez oporavnih hookova i s čistim driverom preskače očitavanje sata, očitavanje ostaje na zadnjoj poziciji napredovanja; naknadno priključeni relativni deadlineovi i periodički tickovi prvo svježaju to očitavanje satom, tek se onda rješavaju u apsolutno vrijeme. Re-entrance unutar vlastito voženog futurea odmah vraća grešku.
- `poll_step`: neprekidno provodi jednu rundu lokalnog proračuna, prikuplja I/O strogo koristeći `Duration::ZERO` bez blokiranja pozivne niti, te vraća `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` kako bi domaći ciklus događaja korisničkog sučelja rasporedio sljedeće zakazivanje.
- Implementira `Clock` i `LocalSpawn`; destruktor zatvara signale fiksne sekvence, poništava zadatke, usklađuje radne niti i oslobađa upravljača.

`SystemClock` koristi `Instant` kao polaznu točku, očitavanje je monoton u nanosekundama, isključuje vrijeme sustavnog spavanja, dostupan samo pod `std`. Na bare-metalu pozivatelj vlastiti `Clock` ulazi putem `with_clock`.

### Kontekst jezgre i zadaci

`CoreContext` drži red spremnosti, tablicu aktivnih zadataka, vremensku točku, međuprocesorsku kutiju kartica i bazen blokiranja.

- `new`, `with_now_ns`: kreiranje iz nule ili s danim mjeranjem.
- `enter`: ulazi u kontekst sve dok se `CoreGuard` ne dekonstruira; `spawn` i `spawn_in` izvode zadatke u zadanoj ili navedenoj skupini; `set_group_share` i `group_share` čitaju i zapisuju udio skupine.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvedite jedan krug kooperativnog budžeta, pokrenite do neaktivnosti, ili obradite samo udaljene kartice.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: pomiču i upituju vremensku liniju; `next_deadline_ns` čita predmemorirane vrijednosti ažurirane pri svakom pričvršćivanju, poništavanju i pomaku, a samo upit ne posuđuje vremenski kotač.
- `next_slab_reclaim_ns`: sljedeći 1 Hz impuls za povrat praznih utora zadataka, vraća vrijednost samo ako postoje predmemorirani blokovi; ako je vrijednost već dosegla `u64::MAX` i dodavanje još jednog impulsa prouzročilo bi prelijevanje, vraća `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` postoje samo u `std`.

Red spremnosti pokreću `CoreContext::drive_budget` i `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` i `clear` detalji su unutrašnjeg rasporeda krate. `drive_budget` vraća `DriveStat { polled, has_more }`. `COOP_BUDGET` javna je suradnička kvota; kapacitet kružnog reda, gornja granica uzastopnih LIFO izvlačenja i fiksni oblikovi unutarnje su konstante rasporeda krate i nemaju vanjska imena.

- Ulazne točke za slobodno izvršavanje: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` raspoređuju zadatke u trenutno ulaznom kontekstu te upituju ili prilagođavaju težinu skupine.
- Suradničko ustupanje i prekid: `yield_now` vraća `YieldNow`, ustupa izvršavanje jedanput i prepušta ponovno raspoređivanje FIFO strani; `maybe_yield` vraća `MaybeYield` i ustupa samo kad istekne vremenski kvant; `need_preempt`, `preempt_slice_ns` i `set_preempt_slice_ns` čitaju i postavljaju suradnički vremenski kvant po jezgri (zadano `DEFAULT_PREEMPT_SLICE_NS`).
- Ponderirana grupa raspoređivanja: `SchedGroup` (koji sadrži `DEFAULT`, `from_raw`, `as_u8` i `index`) označava broj grupe, gornji prag je `MAX_SCHED_GROUP`, a zadana težina je `DEFAULT_SHARE`.
- Kombinatori bez dodjele: `join`, `try_join`, `select` i `Either` konkurentno ispituju ili natječu fiksne operande na steku pozivatelja.
- Ručke zadataka: `RawTask` osigurava raspoređivanje, otkazivanje, buđenje i povezivanje na razini zadatka; `TaskSched` ugovor je o raspoređivanju koji zadatak nosi, `TaskHdr` je fiksna zaglavlja zadatka od 56 bajtova, a `current_owner_id` vraća broj vlasnika trenutačne niti.

Zadaci koji čekaju `JoinHandle<T>` se raspoređuju na FIFO kraj putem obavijesti o završetku, a ne na najskoriji wake slot: zadataci iste razine koji su upravo završili obično se završavaju u istom krugu, pokretanje joinera prvi bi ga samo ponovno blokiralo. `JoinHandle<T>` implementira `Future<Output = ExecResult<T>>`, pod `std` ovaj alias jest `io::Result<T>`, na bare-metalu alocacijski-agnostic `hio_trait::IoResult<T>`; osigurava `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` na rezultatu osigurava `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, čime se otkazivanje i panika mogu razlikovati.

### Vremensko planiranje

`TimerWheel` je vremenski kotač s četiri stupnja bitovne slike; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` i `next_deadline_ns` pokrivaju priključivanje, poništavanje, napredovanje i upitivanje; `SLOT_CNT` i `WHEEL_SPAN` unutarnje su konstante rasporeda krate, `NS_PER_TICK` javno je zadana jedinica vremenskog koraka, a `NS_PER_TICK_NZ` njezin je oblik `NonZeroU64` namijenjen konstruktorima koraka; `tick_ns` i `span_ns` izvješćuju o aktivnoj jedinici koraka i najduljem predstavljanom razdoblju. `WHEEL_SPAN` uvijek se računa u jedinicama koraka (2²⁴ tik), pa vrijedi `span_ns = WHEEL_SPAN × tick_ns`: zadano 1 ms iznosi otprilike 4,7 sata, 250 µs otprilike 70 minuta, 125 µs otprilike 35 minuta.

`sleep` i `sleep_until` vraćaju `Sleep` s ugrađenim `TimerNode`, bez dodjele memorije; čvor se inicijalizira na mjestu pri prvom ispitivanju, pa je unutarnji future spreman; `Timeout` koji se nikada ne ispituje samo zapiše opis roka i ne izgradi čvor, a `node` prije prvog ispitivanja vraća `None`. `timeout` i `timeout_at` vraćaju `Timeout<F>`, prekoračenje roka prijavljuje `Elapsed`; `interval` vraća `Interval`, a `tick` napreduje po periodu i preskače zalegle impulse. `Deadline` prihvaća `Instant` (samo `std`) ili očitanje u nanosekundama. `TimerSlot` je ponovno upotrebljiv utor za tajmer koji se na mjestu može ponovno `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` i `poll_elapsed`; ponovno postavljanje na isti rok predstavlja praznu operaciju.

`now_ns`, `now_ms`, `try_now_ns` i `try_now_ms` čitaju monotonu satnicu trenutačno ulaznog konteksta; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` i `try_set_wall_clock_us` (samo `std`) čitaju i pišu lijenivo kalibriranu Unix zidnu satnicu.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` upravlja 1 Hz reclaimer hookom aktiviranim pri ulazu u kontekst, s periodom `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` izvještava o broju pokrenutih čvorova i izvršenih hookova u jednom napretku. `ReclaimId` bilježi vlasnički kontekst i ključ utora s generacijom, te je `!Send`; `ReclaimSlot` u host strukturi putem RAII upravlja idempotentnom registracijom i deregistracijom pri destruciji. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` i `WakeHookId` upravlja niskootpornim callbackovima koji se izvršavaju odmah nakon povratka iz kernel blokiranja.

`WeakReclaim<T>` spušta `Rc<T>` na slabu referencu i zatim se registrira; ritam oslobađanja ne produljuje vijek trajanja vlasnika: svaki takat pokušava nadograditi referencu samo jednom, kada je vlasnik oslobođen postaje prazna operacija, `is_alive` i `has_reclaim` vraćaju `false`, a prazan ciklus na temelju toga neograničeno pauzira. `new` obavija vlasnika, `is_alive` izravno provjerava živost.

Nakon što se sat napreduje do `u64::MAX`, sljedeći tick ne postoji: upit za deadline reclaimer vraća `None`, fire se također tretira kao bez deadlinea, petlja ne spinira s nultim timeoutom, a hookovi se ne ponavljaju svaku rundu.

### Bazen blokiranja

Blokirajući bazen u cijelosti se nalazi pod `std` featureom. `BlockingPool` stvara prvu worker nit tek pri prvom `spawn`; niti prazne duže od `idle_timeout` same se prekida.

- `new(cfg)`, `with_wake(cfg, wake)`: stvara spremnik prema konfiguraciji; drugi dodaje izvor buđenja ciklusa.
- `spawn`: predaja closurea i povraćanje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: praćenje brojača ili gašenje bazena.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: zadano ograničenje `DEFAULT_MAX_THREAD`, zadana idle timeout `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` je hook koji se izvršava jednom prije prvog taska svake radne niti, zadano ne radi ništa; platforma ga može koristiti za postavljanje veze na energy-efficient jezgre ili background QoS.
- `BlockingHandle` implementira `Future<Output = io::Result<R>>`, nudi `is_finished`, `cancel` i `abort`; odbacivanje upravljača poništava zadatak.
- `spawn_blocking`, `try_spawn_blocking` i `worker_stack_byte`: podnose closure trenutnom aktivnom kontekstu ili izračunavaju donju granicu steka radne niti (najmanje 8 MiB, poštujući `RUST_MIN_STACK`).

### Međuprocesorsko buđenje i greške

- `WakeDrainQueue` i `WakeReturn`: `WakeDrainQueue` je sanduk za primanje ticketa na strani vlasničke niti, `set_remote_wake` instalira ciklički wake izvor; `WakeReturn` je producer handle koji se predaje udaljenoj niti. Ticketi između jezgara idu izravno na pokazivač sanduka za primanje u task recordu, bez prolaska kroz registar i bez locka; sanduk se ponovno koristi po generacijama, ticketi s neusklađenom generacijom vraćaju se pošiljatelju nepromijenjeni, a pri destruciji konteksta vraćaju se u process-wide reuse pool.
- `CoreState` i `TaskWakeRef`: `CoreState` enkapsulira cross-thread sleep edge gating i izvozi četiri konstante stanja: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` i `CORE_PENDING`; `TaskWakeRef` je 8-bajtni zero-atom direct wake handle; konstrukcija, buđenje i oslobađanje na vlasničkoj niti svi su bez atomskih operacija.
- `UiWakeBridge`: objedinjuje cross-thread wake signale oko platformskog `UiWakeAdapter`, pruža `new`, `adapter`, `is_armed` i `rearm_latch`.
- `BareCoreTlsSlot` i `register_bare_tls_hook`: dostupni isključivo pod `not(feature = "std")`, služe bare-metal platformama za objavu per-core statičkih utora i callbackova.
- `ExecError`：razlikuje otkazivanje zadatka, krah zadatka, nedostatak izvršitelja i zatvaranje izvršitelja; u `std` se pretvara u `std::io::Error`, a u okruženju bez standardne biblioteke u `hio_trait::IoError`, pri čemu se konkretan uzrok kodira u polje izvornog koda sustava, pa `JoinResultExt` i dalje može razlikovati otkazivanje od kraha. `TaskWakeRef` zadržava 8-bajtni atomski rukohvat nule, a `TaskHdr` zadržava 56 bajtova; oba su veličina fiksirana kompilacijskom provjerom `assert_size!`.

## Detalji procjene performansi

${ ./bench/detail.md }
