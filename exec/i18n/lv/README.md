# hio_exec

hio vienkodola laukšanas kodols. Viena operētājsistēmas pavediena ekskluzīvi izmanto vienu izpildes kodolu; uzdevumi, gatavības rindiņas, laika riteņi un bloķējošais baseins visi pieder šim pavedienam. Laukšanas karais ceļš nelieto slēgas un neizdod atomāras komandas.

Augšslāņiem tas sniedz trīs lietas: izveidot un pamodīt uzdevumu, pamodīt uzdevumu atbilstoši galvenajam laikam un pārsniegt bloķējošos izsaukumus pavedieniem ārpus kodola. Pabeigšanas notikumi tiek piegādāti no izsauceša vadītāja, tāpēc tas pats kodols strādā gan reālos platformas vadītājos, gan tīri atmiņā balstītos deterministiskos testu backendos.

## Veiktspējas izvērtēšana

${ ./bench.md }

## Galvenās īpašības

- Nobīdīta atsauces skaitīšana: 56 baitu uzdevuma galva īpašnieka pavedienā izmanto parasto skaitītāju; tikai starpkodolu klonētie pamodinātāji izmanto attālās skaitīšanas ceļu; lokālā pamodināšana, klonēšana un atbrīvošana ir parastas lasīšanas-rakstīšanas operācijas.
- Lapu sadalīta uzdevumu spragā: piecas izmēra klases no 128 līdz 2048 baitiem, līdzinātas pēc 16 baitu, izgrieztas blokos no 16 KiB lapām. Katrs kodols kešatmiņā glabā brīvos blokus; atvasināšanas un pabeigšanas karais ceļš nelieto atomāras komandas, un adreses uzdevuma dzīves laikā nemainās. Kad visi lapas bloki tiek atgriezti, lapa tieši nodod globālajam sadalītājam; izmēra klase, kura viens 1 Hz takts periods nav izmantota, izskalo kešatmiņas blokus atpakaļ lapā, tāpēc brīvi kodoli ilgu laiku neuzglabā atmiņu. Līdzināšanas prasības, kas pārsniedz 16 baitus, `future` atpakaļizvērš uz neatkarīgu kaudzes sadalīšanu.
- Nulle atomāru saknes modināšana: `block_on` saknes `future` modinātājs ievieto atsauces skaitītāju un modināšanas biti īpašnieka pavediena parastos šūnās; vietējā modināšana, klonēšana un atbrīvošana nelieto atomāras komandas. Tikai klonēts citam pavedienam modinātājs tiek paaugstināts līdz spēcīgai atsaucei un paziņo cīku caur atomāriem laukiem. Starpkodolu modināšana tiek izsuta caur vienu slēgu brīvu ābola spragā; katrai modināšanai vairs netiek lietota slēga. Saņemot izslēgšanas signālu, vispirms gaida, kamēr ceļā esošie starpkodolu signāli iziet, tad atlikušās vietējās atsauces pārvērš par spēcīgo atsauces skaitītāju; vēlu modinātājus atgriež pēdējais pavediens, kas tos atbrīvo.
- Viena ienākšana ciklā: izpildītājs katrā ritā veic tikai vienu konteksta ienākšanu; modināšanas čekas, laika virzīšana un uzdevumu piedziņš lieto kopīgi to pašu ienākas stāvokli. Rits bez saskaitītājiem katrā 64 ritu takts lēni paraugus atgriež pulksteni; brīvs vai tīri vietējs cikls vairs katrā ritā nelaso pulksteni.
- Tālu galu modināšanas virzīts adaptīvais spins: tikai tad, kad tiešām starpkodolu atpakaļplūsmas čekas, vai saknes `future` konstatē tālu galu modināšanu, palīg budžets tiek iestats uz `SHORT_SPIN_CNT`; katrā spinā, ja darbs netiek sagaidīts, tas samazina par pusi. Tīrs vienkodola I/O cikls tāpēc pirms kodola gaidīšanas veic nulle spinu, un tālu galu ražotāja sprādzienā spēj saukt nākamo modināšanu tieši pēc tam.
- Uzdevumi nesatur atsauces: uzdevumi, kas atvasināti caur kodola kontekstu, reģistrē tikai konteksta numuru, ienākošās kastes rādītāju un paaudzi; izveidē un atbrīvošanā katrā reizi viena atsauce mazāk. Starpkodolu čekas tieši nonāk šajā ienākošajā kastē; vairs neskenē globālo reģistru. Ienākošā kaste tiek atjaunota pēc paaudzes; beidzoties derīguma termiņā čekas atgriežas sūtajam, tāpēc vēlu modinātāji neraksta jaunā kontekstā.
- Nulles allokācijas gatavības rinda: 2 KB fiksēts gredzens pastāvīgi atrodas L1 kešatmiņā; papildus viena pēdējā pamodināta slotu un ieplūstošs pārpilnības saistītais saraksts, kas atkārtoti izmanto uzdevuma galvas laukus; pēc krītes rinda atgriežas pie fiksēta aizņemtuma.
- Konstanta laika plānošana: četru līmeņu 64 slotu bitu kartes laika rats kopā aizņem 4 KB; nākamais termiņš tiek aprēķināts vienā solī, rotējot bitu karti un skaitot pēdējos nullīšus, visi tukšie sloti tiek izlaisti; pieejams arī neatkarīgs `TimerSlot`, ko var pārlādēt un atcelt uz vietas. `with_tick_ns` ļauj mainīt soļus uz 250 µs vai
- Maigā sienu pulkstenis un atmodināšanas ķēsi: `now_ns` / `now_ms` nolasā monotonā pulksteņa vērtības no izpildītāja kešatmiņas katrā ciklā, savukārt `wall_clock_us` / `wall_clock_ms` izmanto maigu kalibrēšanu, lai izvairītos no biežiem `clock_gettime` sistēmas izsaukumiem; `register_wake_hook` ļauj savienojumu baseinam vai stāvokļu automātam reģistrēt zemas izmaksas atgriešanās funkcijas pēc kodola atmodināšanas, sadalot tos paaudzēs.
- Svērtu grupu plānošana: palīglīmeņa plānošanas grupas izvēlas optimālo pēc minimālā skalētā virtuālā darba laika; kvotu pārveidošanai izmanto iepriekš aprēķinātus fiksētā komata apgrieztos skaitļus — pietiek ar vienu reizināšanas-summēšanas un vienu pa labi nobīdes operāciju, vairs neveicot veselo skaitļu dalīšanu; katras apsekošanas laikā maksu aprēķina pēc sienu pulksteņa starpības, un vienas maksas aprēķina augšējo robežu nosaka kooperatīvais laika šķēlums — kodola pavediena operētājsistēmas izraisītais pārtraukums netiek pieskaitīts pārtraukto grupu bilancei; patiesa bloķēšana funkcijā `poll` tiek pieskaitīta arī tikai kā viens laika šķēlums, jo tā jau izlieto visu kodolu, un bloķētajiem uzdevumiem pēc būtības būtu jāiet bloķēšanas baseinā; kodoli, kas nekad nav izmantojuši palīglīmeņa grupas, pilnībā izlaiž neaktivitātes atiestatīšanu.
- Brīvās atmiņas atgriešana: 1 Hz atgriešanas ābols seko ciklam; spragu tabulas, bufera baseini vai piedziņš var izmantot to, lai atgrieztu brīvu fizisko atmiņu, bez specializēta saskaitītāja uzdevuma. Āboli tiek glabāti blīvā spragu tabulā ar paaudzes numuriem; reģistrācijas atcelšana un dzīvības pārbaude ir konstantā laikā, takts kadri lieto kopīgu buferi, un stabilā darbībā vairs nesadala atmiņu. Uzdevumu spragu tabulas brīvās izmēra klases arī ir piesaistītas šim taktam, un tikai tad, kad tiešām ir kešatmiņas bloki, nākamā atgriešana iekļauj palīg augšējā robežā.
- Mēma bloķējošā baseina palaišana: darba pavediens tiek izveidots tikai ar pirmo bloķējošo uzdevumu; pēc brīvā laika izbeigšanās pavediens pats beidzas; kodoli, kas nelieto bloķējošo spēju, atstāj bez atliekām pavedieniem. Rezultāts tiek atgriezts caur slēgu brīvu vienvērtības kanālu; gaidītājs, pārbaudot, nelieto slēgas, un atcelšana un baseina aizvēršana tiek pārvērstas skaidrās kļūdās.
- Kārtīga slēgšana: izpildītājs vispirms aizver saknes pamodināšanu, tad atceļ aktīvos uzdevumus, notīra laika ripu, apvieno darba pavedienus un visbeidzot atbrīvo vadītāju; aizkavēta pamodināšana trāpa tikai jau aizvērtajam signālam.
- `no_std` + `alloc` divceļu: noklusējuma `std` īpašība sniedz sistēmas pulksteni, bloķējošo pavedienu baseinu un standarta bibliotēkas kļūdu pārveidošanu; izslēdzot noklusējuma īpašības, laukšanas kodols, laika ritenis un čekas ienākošā kaste pilnībā tiek kompilēti, vietējais stāvoklis tiek pārnests vienuificētā spragu saskarnē; kailmašīnas platformas var reģistrēt "pašreizējā kodola numurs + katram kodolam spragām rādītājs" atpakaļsaukumu ar `register_bare_tls_hook`; ja nav reģistrēts, izmanto kodola 0 iebūvēto statisko spragu.

## Failu izkārtojums

- `src/lib.rs`: pakotnes līmeņa pārskats un publisko saskarņu eksportēšana.
- `src/task/`: uzdevumu galvenes, nobīdītā atsauce uz skaitītāju, stāvokļu automāts un jēli uzdevumu rokturi.
- `src/slab.rs`: koda kodola izmēra klases uzdevumu spraugu kešatmiņas, 16 KiB lapu sadalīšana blokos un atgūšana lapu līmenī.
- `src/tls.rs`: kodolam lokālu stāvokļu vienotas spraugas, saimniekpavedienu lokālie dati un jēlmašīnas spraugu atgriešanās funkcijas.
- `src/cold_mutex.rs`: aukstā ceļa savstarpējā izslēgšana: saimniekpavediena `Mutex` vai jēlmašīnas viena baita pašgriešanās slēdzene.
- `src/portable.rs`: panikas savākšana, atsauce skaitītāja pārplūšanas izraisīta izbeigšanās un atdošanas atkārtota mēģināšana.
- `src/waker.rs`: divceļu atmodināšanas tabula, aizņēmuma atmodinātāji un starpkodolu biļešu ienākošais kaste.
- `src/queue/`: gatavības gredzens, pārplūdes savienotais saraksts, kooperatīvais budžets un kodola konteksts.
- `src/sched/`: laika šķēļu kooperatīvā un izrautā pārvaldība, kā arī svērtās taisnīgās rindas (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: laika rats, miega un laika limitēšanas primitīvi, periodiskie taimeri, uz vietas pārlādējams `TimerSlot`, 1 Hz atgūšanas āķis (`ReclaimSlot`) un pēc modināšanas izpildāms āķis.
- `src/blocking.rs`: pēc pieprasījuma izveidots un neaktivitātes gadījumā izbeidzamais bloķēšanas pavedienu baseins (tikai `std`).
- `src/blocking_job.rs`: bloķējošo uzdevumu tipu izdzēšanas vienība, rezultāta vienas vērtības slota un `BlockingHandle` (tikai `std`).
- `src/stack.rs`: darba pavedienu steka apakšējās robežas aprēķins (`worker_stack_byte`, tikai `std`).
- `src/exec/`: izpildītāja cikls, sistēmas pulkstenis un slēgšanas secība.
- `src/step.rs`: nebloķējošs viena soļa virzīšanas tilts saimnieka notikumu ciklam (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: trīs stāvokļu kodola miega malu vārti `CoreState` un bez atomārajām operācijām tieši pieslēgts modināšanas rokturis `TaskWakeRef`.
- `src/ui_wake.rs`: starp pavedieniem apvienojošs saimnieka UI modināšanas tilts `UiWakeBridge`.
- `src/join.rs`: uzdevumu savienošanas rokturi un rezultātu paplašinājumi.
- `src/comb.rs`: nulles atmiņas piešķiršanas `join`, `try_join`, `select` un `Either`.
- `src/error.rs`: uzdevumu neveiksmes iemesli.
- `examples/exec_loop.rs`: pilnīgs demonstrējums: uzdevumu atvasināšana, atdošana, laika noteikšana, bloķēšana un tīrīšana slēgšanas laikā.

## Lietošana un saskarnes

```rust
//! Deterministiskā aizmugurējā moduļa vadīta `Executor`: atvasina uzdevumus,
//! sadarbojas piešķiršanā, gaida `sleep`, `interval` un `timeout`, atbrīvo
//! bloķējošu slēgtu formulu, pievieno 1 Hz atgriešanas ābolu, un demonstrē izpildītāja iznīcināšanas
//! laikā aizmugurējo uzdevumu atcelšanu.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Skaita saņemto atgriešanas takto skaitu.
struct TickHook {
  /// Saņemto taktu skaits.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Iestata karogu, kad tas turētā `future` tiek izmests.
struct DropProbe {
  /// Karoga, kas kopā ar galveno pavedienu.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrācijas vāktā vērtība.
struct Summary {
  /// Atvasināta uzdevuma izvads, lasīts caur `JoinResultExt`.
  joined: u32,
  /// Caurs brīvu ieejas punktu atvasināta uzdevuma izvads.
  nested: u32,
  /// Atbrīvotā bloķējošā slēgta formulas izvads.
  offloaded: u32,
  /// Atgriešanas taktu skaits saknes `future` gulēšanas laikā.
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
    // Atvasinātais uzdevums trīs reizes piešķir pirms izveidot vērtību.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Brīvais ieejas punkts norāda šī pavediena ienākas kontekstu.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloķējošā slēgtā formula darbojas ārpus kodola un atgriež rezultātu caur ciklu.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Viens takts katru periodu, nodrošināts ar to pašu 4 KB laika riteņa.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Iekšējais `sleep` pārsniedz noslēguma laiku, tāpēc sacensība vispirms beidzas.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Atceltais uzdevums ziņo par atcelšanu, nevis atgriež vērtību.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulēts pulkstenis pārkāpj intervālu, un 1 Hz ābols tiek aktivizēts.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Aizmugurējo uzdevumu palīg ir šeit; izpildītāja izmestana to atceļ.
    // Izpētes punkts tiek uzņemts `future`, tāpēc nenovērtētais uzdevums to vienmēr izmet.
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

Pilnu paraugu skatīt `examples/exec_loop.rs`; tas darbojas deterministiskā testu backendā.

## Saskarnes

### Izpildītājs

`Executor<D, C = SystemClock>` `std` vidē pēc noklusējuma piesaista sistēmas pulksteni, apvienojot viena kodola kontekstu ar vienu virzītāju; bezoperētājsistēmā `not(feature = "std")` sistēmas pulksteņa nav, tāpēc `Executor<D, C>` pulksteņa tipam jānorāda tieši. Viena un tā pati ģeneriskā implementācija atbalsta abus būvējumus, un cikla izpildes un aizvēršanas secība ir jāraksta tikai vienreiz.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: konstruē attiecīgi ar sistēmas pulksteni (pēc noklusējuma vai ar norādītu ratu intervālu), paša virzītāja pulksteni vai jebkuru citu pulksteni; `new` un `with_tick_ns` ir pieejami tikai `std` vidē.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: atgūst virzītāju, kodola kontekstu, cikla modināšanas rokturi, ienāk kontekstā vai iegūst attiecīgā kodola `CoreState` miega malu vārtus.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: izveido uzdevumu noklusējuma grupā vai norādītajā `SchedGroup` un iestata vai nolasa plānošanas grupas daļu.
- `spawn_blocking`, `set_blocking_cfg`: nodod bloķējošu slēgumu un pirms pūļa izveides iestata tā konfigurāciju; abi ir pieejami tikai `std` vidē.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: instalē vai nolasa apsekošanas budžetu; `PollBudget` ietver kooperatīvo uzdevumu budžetu un lietotāja režīma aizņemtas apsekošanas budžetu. `from_mode` kartē `PollMode::BusyPoll` uz pašgriešanās logu, kas nepārsniedz `MAX_BUSY_POLL_US` (50 µs), bet pārējās gaidīšanas stratēģijas saglabā pārtraukumu budžetu; `set_backoff_from_profile` ierīces profila pašgriešanās un atkāpšanās dziļumu ieraksta globālajā atkāpšanās konfigurācijā.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: pievieno vai noņem 1 Hz atgūšanas āķi vai modināšanas atgriezenisko saiti, kas tiek izpildīta pēc bloķējošās gaidīšanas beigām.
- `set_ui_wake`, `clear_ui_wake`: instalē vai atinstalē `UiWakeBridge`, lai attālināta modināšana apvienotu saimnieka UI notikumu cikla aktivizēšanu, un automātiski pārlādē malu fiksatoru pirms katra `poll_step`.
- `block_on`: piedzina saknes `future`. Katrā ritā vispirms iztīra starpkodolu čekas, virza laika riteņa un atgriešanas taktu, izpilda vienu sadarbošanās budžetu; vienkodola ārais ceļš tieši ienāk nākamā rita, ja vietējā rinda, gaidāmajās čekās vai saknes modināšanā ir darbs; tikai tad, ja visas trīs ir tukšas, gaida. Bez saskaitītājiem un, ja piedziņa `has_dirty_reclaim()` ir falsa, pārsūta `None` bez gala gaidīšanas; citādi ar ierobežotu gaidīšanu pēc tuvisākā noslēguma laika. Vietējās tukšās rindas pārbaude nolasīt tikai garuma skaitītāju, neskenē gatavības apli. Ja laika ritenim nav noslēguma laiku, nav atgriešanas ābolu un piedziņa nav netīra, rits izlaiž pulksteņa nolasīšanu; nolasījums paliek iepriekšējā virzīšanas punktā. Pēc tam pievienotie relatīvie noslēguma laiki un periodiskie takti vispirms atsvaidza šo nolasījumu ar pulksteni, tad izsaka to absolūtā laikā. Atkārtota ienākšana pašā piedziņa `future` tieši dala kļūdu.
- `poll_step`: nebloķējoši izpilda vienu vietējā budžeta ciklu; I/O apstrādei stingri izmanto `Duration::ZERO`, nebloķējot izsaukuma pavedienu, un atgriež `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`, lai saimnieka UI notikumu cikls varētu ieplānot nākamo plānošanu.
- Implementē `Clock` un `LocalSpawn`; destruktors fiksētā secībā aizver signālu, atceļ uzdevumus, apvieno darba pavedienus un atbrīvo vadītāju.

`SystemClock` izmanto `Instant` kā izvirzīšanās punktu; nolasījums ir monotoni nanosekundes, izslēdzot sistēmas guļans laiku; pieejams tikai `std` kontekstā. Kailmašīnā saucējs pārsūta savu `Clock` caur `with_clock`.

### Kodola konteksts un uzdevumi

`CoreContext` satur gatavības rindu, aktīvo uzdevumu tabulu, laika ripu, starpkodolu biļešu ienākošo pasta kastīti un bloķējošo bāku.

- `new`, `with_now_ns`: izveido no nulles vai no dotā nolasījuma.
- `enter`: ienāk kontekstā līdz `CoreGuard` destrukcijai; `spawn` un `spawn_in` izveido uzdevumus noklusējuma grupā vai norādītajā grupā; `set_group_share` un `group_share` lasa vai iestata grupas daļu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izpilda viena sadarbības budžeta kārta, darbojas līdz bezdarbībai vai apstrādā tikai attālās biļetes.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: virza un nolasī laika līniju; `next_deadline_ns` nolasī buferētos datus, kas atjaunināti ikreiz, kad uzdevums tiek pieslēgts, atvienots vai virzīts uz priekšu, un pats nolasīšanas darbība nelieto laika ratu.
- `next_slab_reclaim_ns`: nākamais 1 Hz impulss uzdevumu slotu brīvo vietu atgūšanai; to atgriež tikai tad, ja ir buferēti bloki. Ja skaitītājs jau sasniedzis `u64::MAX` un nākamais impulss izraisītu pārplūdu, tiek atgriezts `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ir pieejami tikai `std` vidē.

Gatavības rindu vada `CoreContext::drive_budget` un `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` un `clear` ir crate iekšējas izkārtojuma detaļas. `drive_budget` atgriež `DriveStat { polled, has_more }`. `COOP_BUDGET` ir publiskais kooperatīvais budžets; gredzena ietilpība, LIFO secīgas izņemšanas augšējā robeža un fiksētā forma ir crate iekšēji izkārtojuma konstanti, kuras ārpusē neizsauc ar nosaukumiem.

- Brīvie ieejas punkti: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` — izveido uzdevumus pašreizējā kontekstā un nolasī vai maina grupas svaru.
- Sadarbības atkāpšanās un pārraušana: `yield_now` atgriež `YieldNow`, atkāpjas vienu reizi un nodod pārgrupēšanu FIFO galam; `maybe_yield` atgriež `MaybeYield` un atkāpjas tikai tad, ja beidzas laika porcija; `need_preempt`, `preempt_slice_ns` un `set_preempt_slice_ns` lasa un konfigurē katra kodola sadarbības laika porciju (noklusējums `DEFAULT_PREEMPT_SLICE_NS`).
- Svērtās plānošanas grupas: `SchedGroup` (kas ietver `DEFAULT`, `from_raw`, `as_u8` un `index`) identificē grupas numuru; augšējais slieksnis ir `MAX_SCHED_GROUP`, noklusējuma svars ir `DEFAULT_SHARE`.
- Bez-atvēlējuma kombinatori: `join`, `try_join`, `select` un `Either` izsaukēja stekā veic fiksēta argumentu skaita paralēlo aptauju vai sacīkstes.
- Uzdevumu rokturi: `RawTask` nodrošina uzdevuma līmeņa plānošanu, anulēšanu, modināšanu un savienošanu; `TaskSched` ir uzdevumam pievienotais plānotāja saskaņojums, `TaskHdr` ir fiksēta 56 baitu uzdevuma galviņa, bet `current_owner_id` atgriež pašreizējā pavediena īpašnieka numuru.

Gaidīšanas `JoinHandle<T>` sapīšanas uzdevums tiek izkļauts uz FIFO galu, nevis uz tuvākā modināšanas spragu: tikko pabeigtu viena līmeņa uzdevumi parasti beidzas tajā pašā ritā, un sapīšanas puses atbrīvošana to vienkārši atkal nobloķē. `JoinHandle<T>` realizē `Future<Output = ExecResult<T>>`; `std` kontekstā šis sinonīms ir `io::Result<T>`, kailmašā tas ir atmiņai neatkarīgs `hio_trait::IoResult<T>`; nodrošina `is_finished`, `cancel`, `detach` un `abort`. `JoinResultExt` sniedz `exec_error`, `is_cancelled`, `is_panicked` un `unwrap_or_cancel` rezultātā, ļaujot atcelšanu un paniku apstrādāt atsevišķi.

### Sinhronizācija

`TimerWheel` ir četru līmeņu bitu karte laika rats; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` un `next_deadline_ns` aptver piesaistīšanu, atcelšanu, pārejošanu un vaicājumus; `SLOT_CNT` un `WHEEL_SPAN` ir crate iekšējas izkārtojuma konstantes, `NS_PER_TICK` ir publiskais noklusētais soļa izmērs, `NS_PER_TICK_NZ` ir tā `NonZeroU64` forma, ko izmanto soļa konstruktori; `tick_ns` un `span_ns` norāda darbības laika soli un izteicamo maksimālo ilgumu. `WHEEL_SPAN` vienmēr tiek skaitīts soļos (2²⁣⁴ sitieni), tādēļ `span_ns = WHEEL_SPAN × tick_ns`: noklusētie 1 ms ir aptuveni 4,7 stundas, 250 µs — aptuveni 70 minūtes, 125 µs — aptuveni 35 minūtes.

`sleep` un `sleep_until` atgriež `Sleep` ar iebūvētu `TimerNode`, neveicot atmiņas atvēli; mezgls tiek inicializēts vietā jau pirmās aptaujas laikā, tāpēc iekšējais future ir gatavs, bet `Timeout`, kas nekad netiek aptaujāts, ieraksta tikai termiņa aprakstu, neizveidojot mezglu; `node` pirms pirmās aptaujas atgriež `None`. `timeout` un `timeout_at` atgriež `Timeout<F>`, pārsniegšana tiek ziņota kā `Elapsed`; `interval` atgriež `Interval`, bet `tick` virza ar noteiktu periodu un izlaiž uzkrātos impulsus. `Deadline` pieņem `Instant` (tikai `std`) vai nanosekunžu lasījumu. `TimerSlot` ir atkārtoti izmantojams taimera slots, ko vietā var atkārtoti konfigurēt ar `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` un `poll_elapsed`; pārkonfigurēšana uz to pašu termiņu ir tukša darbība.

`now_ns`, `now_ms`, `try_now_ns` un `try_now_ms` lasa monotono pulksteni pašreizējā ienākšanas kontekstā; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` un `try_set_wall_clock_us` (tikai `std`) lasa un raksta slinki kalibrētu Unix sienas pulksteni.

`register_reclaim`, `try_register_reclaim` un `unregister_reclaim` pārvalda 1 Hz atgūšanas āķus, kas tiek izpildīti, ienākot kontekstā, ar periodu `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ziņo par vienā virzījumā aktivizēto mezglu un izpildīto āķu skaitu. `ReclaimId` reģistrē īpašnieka kontekstu un slota atslēgu ar paaudzes numuru, turklāt tas ir `!Send`; `ReclaimSlot` saimniekstruktūrā ar RAII pārvalda idempotentu reģistrāciju un destruktora atreģistrāciju. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` un `WakeHookId` pārvalda zemas slodzes atgriezeniskos izsaukumus, kas tiek izpildīti tūlīt pēc kodola bloķējošā izsaukuma atgriešanās.

`WeakReclaim<T>` reģistrē pēc `Rc<T>` samazināšanas līdz vājai atsaucei; atgūšanas ritms nepagarina īpašnieka mūžu: katrs ritms mēģina paaugstināt tikai vienu reizi, ja īpašnieks jau atbrīvots, tas kļūst par tukšu operāciju; gan `is_alive`, gan `has_reclaim` atgriež `false`, un darblessas cikls, balstoties uz to, bezgala apstājas. `new` ietīno īpašnieku, `is_alive` tieši pārbaža dzīvotspēju.

Pēc pulksteņa virzīšanas līdz `u64::MAX` nākamais impulss vairs nepastāv: atgūšanas termiņa vaicājums atgriež `None`, aktivizēšana tiek apstrādāta kā bez termiņa, cikls neveic tukšo apvērzienu ar nullu pāreju un āķi netiek atkārtoti izpildīti katrā kārtā.

### Bloķējošā bāka

Bloķējošais baseins pilnībā atrodas `std` īpašībā. `BlockingPool` izveido pirmo darba pavedienu tikai pirmajā `spawn`; pavediens, kura brīvais laiks pārsniedz `idle_timeout`, pats beidzas.

- `new(cfg)`, `with_wake(cfg, wake)`: veido kopojumu pēc konfigurācijas; otrais piedāvā arī cikla modināšanas avotu.
- `spawn`: iesniedz slēdzeni un atgriež `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: novērot skaitītājus vai aizvērt bāku.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: noklusējuma augšējais slieksnis ir `DEFAULT_MAX_THREAD`, noklusējuma neaktivitātes laiks — `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` ir āķis, ko katrs darba pavediens izpilda vienu reizi pirms pirmā uzdevuma; noklusējuma tas neko nedara, un platforma to var izmantot, lai iestatītu energoefektīvā kodola piesaisti vai fona QoS.
- `BlockingHandle` implementē `Future<Output = io::Result<R>>`, nodrošojot `is_finished`, `cancel` un `abort`; rokas pamešana atceļ uzdevumu.
- `spawn_blocking`, `try_spawn_blocking` un `worker_stack_byte`: nosūta slēgumu pašreizējā ienākšanas kontekstā vai aprēķina darba pavediena steka apakšējo robežu (vismaz 8 MiB, atbildot uz `RUST_MIN_STACK`).

### Starpkodolu pamodināšana un kļūdas

- `WakeDrainQueue` un `WakeReturn`: `WakeDrainQueue` ir īpašniekpavediena biļešu saņēmējpasta lodziņš, bet `set_remote_wake` instalē ciklisku modināšanas avotu; `WakeReturn` ir ražotāja rokturis, ko nodod attālinātajam pavedienam. Starpkodolu biļetes nonāk tieši uz uzdevuma ieraksta saņēmējpasta rādītāja, neizmantojot nevienu reģistru un slēdzeni; saņēmējapasts tiek atkārtoti izmantots pa paaudzēm, un biļetes ar neatbilstošu paaudzi tiek atgrieztas nosūtītājam; konteksta iznīcināšanas laikā tās atgriežas procesa iekšējā atkārtotas izmantošanas baseinā.
- `CoreState` un `TaskWakeRef`: `CoreState` ietver starppavedienu miega malas vārtus un nodod četrus stāvokļa konstantus: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` un `CORE_PENDING`; `TaskWakeRef` ir 8 baitu nulles-atomu tiešās modināšanas rokturis, kura izveide, modināšana un atbrīvošana īpašniekpavedienā ir nulles-atomu darbības.
- `UiWakeBridge`: ap platformas `UiWakeAdapter` apvieno starppavedienu modināšanas signālus un nodrošina `new`, `adapter`, `is_armed` un `rearm_latch`.
- `BareCoreTlsSlot` un `register_bare_tls_hook`: pieejami tikai ar `not(feature = "std")`, izmantoti bezapstrādātāja platformām, lai publicētu katra kodola statisko slotu un atgriezeniskos izsaukumus.
- `ExecError`：nošķir uzdevuma pārtraukšanu, uzdevuma paniku, izpildītāja trūkumu un izpildītāja aizslēgšanu; `std` režīmā to konvertē par `std::io::Error`, bet bare-metal režīmā — par `hio_trait::IoError`, turklāt konkrēto cēloni kodē oriģinālās sistēmas koda laukā, tādēļ `JoinResultExt` joprojām spēj nošķirt pārtraukšanu no panikas. `TaskWakeRef` saglabā 8 baitu nulli — atomāru rokturi, bet `TaskHdr` — 56 baitus; abus izmērus kompilācijas laikā nostiprina `assert_size!`.

## Veiktspējas izmērinājumu sīki

${ ./bench/detail.md }
