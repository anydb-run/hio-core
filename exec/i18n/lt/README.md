# hio_exec

hio vieno branduolio planavimo branduolys. Viena operacinės sistemos gyva užsiima vienu atlikimo branduoliu; užduotys, paruoštosios eilės, laiko ratas ir blokavimo baseinas priklauso tai gyvai. Karštojoje planavimo kelyje užraktais nenaudojama ir atominių instrukcijų neišsiunčiama.

Aukštesniajam sluoksniui jis teikia tris galimybes: kurti ir pažadinti užduotis, pažadinti užduotis pagal terminus ir perduoti blokuojančius iškvietimus už branduolio esančioms gijoms. Užbaigimo įvykius pateikia iškvietėjo tvarkyklė, todėl tas pats branduolys gali veikti tiek su realios platformos tvarkykle, tiek su deterministiniu testavimo posistemiu, veikiančiu tik atmintyje.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės ypatybės

- Šališkas nuorodų skaičiavimas: 56 baitų užduoties antraštėje savininko gijoje naudojamas įprastas skaitliukas, o nuotolinis skaičiavimas taikomas tik tarp branduolių klonuotiems pažadintuvams; vietiniai pažadinimai, klonavimas ir atlaisvinimas atliekami įprastais skaitymais ir rašymais.
- Puslapinės užduočių laidos: penki dydžių lygiai (nuo 128 iki 2048 B) supjaustomi iš 16 KiB puslapių su 16 B pakopa; kiekvienas branduolys kaše saugo laisvus segmentus. Karštojoje derivacijos ir užbaigimo kelyje atominių instrukcijų neišsiunčiama, adresas nekeičiamas, kol užduotis gyva. Visus puslapio segmentus grąžinus, puslapis tiesiogiai perduodamas globaliam skirstytuvui; dydžio lygis, per vieną 1 Hz žingsnį nesenaudotas, taip pat grąžina kašo segmentus atgal į puslapį, todėl laisvas branduolys ilguoju laiku atminties nenešio. „future", kuriam reikia didesnės nei 16 B pakopos, persijungia į atskirą krūvos priskirtį.
- Nulinis atominių šaknies žadinimas: „block_on" šaknies „future" žadintuvas reference skaičių ir žadinimo bitą laiko savininko gyvos paprastoje vietoje; lokalaus žadinimo, klonavimo ir atpalaidavimo metu atominių instrukcijų nebeatliekama. Tik klonuotas į kitą gyvą žadintuvas atnaujinamas į stiprų reference ir per atominius laukus praneša cirkuliui. Tarpu-branduolinis žadinimas siunčiamas per be-uzrakto kabliuko vietą, todėl kiekvieno žadinimo metu užraktas nebesikreipiamas. Uždarymo signalo metu pirmiausia laukiama, kol atliekami tarpu-branduoliniai signalai baigsis, tada likę vietiniai reference perskaičiuojami į stipriųjų reference skaičių, vėluojantį žadintuvą surinks paskutinė jį atpalaidavusi gyva.
- Vienkartinis įėjimo ciklas: vykdytojas kiekviename rate atlieka tik vieną kartą konteksto įėjimą; žadinimo čekiai, laiko stūmimas ir užduoties varymas naudoja tą patį įėjimo būseną. Rate be laikmačio pagal 64 ratų žingsnį atliekamas lėtas laiko surinkimas, todėl laisvi ar tik vietiniai ciklai kiekviename rate laiko nebekviečia.
- Atokio žadinimo varomas adaptatyvus sukimasis: tik kai tikrai tarpu-branduolinis čekis atgal grąžintas arba šaknės „future" pastebėtas atokis žadinimas, sustojimo biudžetas atnaujinamas į „SHORT_SPIN_CNT"; kiekvienas sukimasis, jei darbo nelaukiama, perpus mažinamas. Grynai vieno branduolio I/O ciklas prieš branduolio laukimą nuli sukimasi, o kai atokas gamintojas atlieka sprogimą, sėkmingai sugauti kitą žadinimą iškart po to.
- Užduotys reference nelaiko: per branduolio kontekstą išvestos užduotys fiksuoja tik konteksto numerį, pašto dėžutės rodyklę ir kartą, generavimui ir atpalaidavimui po vieną reference skaičių mažiau; tarpu-branduoliniai čekiai tiesiogiai krenta į tą pašto dėžutę, globalaus registracijos lentelės skenavimas nebeatliekamas. Pašto dėžutės per kartas panaudojamos, pasenusi čekiai grąžinami siuntėjui, todėl vėluojantys žadintuvai į naują kontekstą neužrašo.
- Paskirstymų nereikalaujanti pasiruošusiųjų eilė: 2 KB fiksuotas žiedas nuolat lieka pirmojo lygio podėlyje, taip pat yra vienas paskutinio pažadinimo lizdas ir intruzinis perpildymo susietasis sąrašas, pakartotinai naudojantis užduoties antraštės laukus; apkrovos antplūdžiui nurimus eilė vėl užima fiksuotą vietą.
- Konstantaus laiko laikmatis: keturių lygių 64 lizdų bitų vaizdinio rato laikrodis užima iš viso 4 KB, kitas terminas apskaičiuojamas vienu bitų vaizdinio posūkiu ir galinių nulių skaičiavimu, visi tuščiai lizdai praleidžiami; taip pat teikiamas nepriklausomas `TimerSlot`, kurį galima perkrauti vietoje ir panaikinti. `with_tick_ns` leidžia pakeisti intervalą į 250 µs arba 500 µs, keturių lygių 64 lizdų struktūra ir 4 KB užimta vieta lieka nepakitusios, viso rato galimas laikotarpis sutrumpėja pagal intervalą; subintervalio terminai eina per tikslų nanosekundžių greitąjį kelią, kol terminas nepasibaigęs, sąrašas lieka nepakitęs, o peržengiant lygius visas pasibaigusio termino sąrašas iš naujo paskirstomas vienu kartu, tame pačiame lizde išlaikoma FIFO tvarka. Masinis panaikinimas perskaičiuoja tik pašalinus dabartinę mažiausią reikšmę, išvengiant poskaitinio peržiūrėjimo.
- Tingus sieninis laikrodis ir pažadinimo kabliukai: `now_ns` / `now_ms` skaito kiekvieno rato vykdytojo talpykloje saugomą monotonišką laikrodį, `wall_clock_us` / `wall_clock_ms` naudojant tingų kalibravimą išvengia dažnų `clock_gettime` sisteminių kvietimų; `register_wake_hook` leidžia ryšio baseinui arba būsenos automatu pagal kartotines reikšmes užregistruoti mažos sąnaudos grįžtamuosius skambučius po branduolio pažadinimo grįžimo.
- Svertinis grupių planavimas: pagalbinės planavimo grupės parenkamos pagal mažiausią suskaidytą virtualųjį vykdymo laiką, dalių konversijai taikomi iš anksto apskaičiuoti fiksuotojo kablelio atvirkštiniai skaičiai — apskaitai pakanka vieno daugybos su papildymu ir vieno poslinkio dešinėn, nebereikia sveikųjų skaičių dalybos; kiekvieno apklausos ciklo metu mokestis skaičiuojamas pagal sieninio laikrodžio skirtumą, vienkartinis apskaičiavimas ribojamas bendradarbiavimo supjaustymo dydžiu; branduolio gijų, kurias perima operacinė sistema, laikas neįskaitomas į perimamą grupę; tikras blokavimas `poll` viduje taip pat įskaitomas tik kaip vienas supjaustymas, nes jis jau užima visą branduolį, o blokuojamos užduotys turėtų būti perduotos blokavimo baseinui; branduoliai, kurie niekada nenaudojo pagalbinės grupės, visiškai praleidžia tuščios būsenos atstatymą.
- Laisvos atminties surinkimas: 1 Hz surinkimo kabliukas stumiamas kartu su cirkliu; laidos lentelė, buferių baseinas ar pavaras tuo galimi grąžinti laisvą fizinių atmintį be specialaus laikmačio užduoties; kabliukas laikomas kartomis aprašytoje tankio laidos lentelėje, registracijos ir gyvumo tikrinimo laikas pastovus, žingsnio snapshot dalijasi tuo pačiu bufferiu, stabiliai dirbant daugiau nebeskuria; užduočių laidos lentelės laisvos dydžio lygiai taip pat prikaldo prie to paties žingsnio ir tik kai tikrai yra kašo segmentai, kitas surinkimo laikas įtraukiamas į sustojimo viršutinę ribą.
- Lėtas blokavimo baseino paleidimas: pirmoji blokavimo užduotis sukuria darbo gyvą, po laisvo laiko galiojimo pabaigos gyva pati išeina; branduoliai, nenaudojantys blokavimo, liekančių gyvų neturi; rezultatai grąžinami per be-uzrakto vienos reikšmės kanalą, lauktojas apžiūrėjant be užrakto, anulavimas ir baseino uždarymas konvertuojami į aiškias klaidas.
- Kontroliuojamas išjungimas: vykdytojas pirmiausia uždaro šakninį pažadinimą, tada atšaukia aktyvias užduotis, išvalo laiko ratą, palaukia darbo gijų užbaigimo ir tik galiausiai atlaisvina tvarkyklę; pavėluoti pažadinimai pataiko tik į jau uždarytą signalą.
- „no_std" + „alloc" dviejų kelių: numatytoji „std" savybė teikia sistemos laikrodį, blokavimo gyvų baseiną ir standartinės bibliotekos klaidų konversiją; išjungus numatytas savybes, planavimo branduolys, laiko ratas ir čekių pašto dėžutė pilnai kompiliuojami; vietinė būsena perkeliama į vieną bendrą laidojimo sąsają; švariame platformoje „register_bare_tls_hook" galima registrą „esamą branduolio numerį + per branduolį laido rodyklę" atšaukimą, neregistruojant – grįžta į 0 branduolio įterptą statinę laidojimo vietą.

## Failų išdėstymas

- `src/lib.rs`: paketo lygmens apžvalga ir viešų sąsajų eksportavimas.
- `src/task/`: užduočių galvutės, poslinkio nuorodų skaičiavimas, būsenos automatai ir pradiniai užduočių rankenos.
- `src/slab.rs`: kiekvieno branduolio dydžio klasės užduočių lizdų talpyklos, 16 KiB puslapių skaidymas ir puslapių lygmens atkūrimas.
- `src/tls.rs`: branduoliui vietos būsenos vieninteliai lizdai, priimančiosios gijos vietiniai duomenys ir tiesioginio mašinos lizdų grįžtamieji skambučiai.
- `src/cold_mutex.rs`: šaltojo kelio tarpusavio išskyrimas: priimančiosios `Mutex` arba tiesioginio mašinos vieno baito saviukimo spyna.
- `src/portable.rs`: panikos suvedimas į taiką, nuorodų skaičiaus perpildymo nutraukimas ir pasitraukimo grąžinimas.
- `src/waker.rs`: dviejų kelių pažadinimo lentelė, pasiskolinti pažadintojai ir tarpbranduoliniai bilietų pašto dėžutės.
- `src/queue/`: paruoštų eilės ratas, perpildymo sąrašas, bendradarbiavimo biudžetas ir branduolio kontekstas.
- `src/sched/`: laiko juostos bendradarbiavimas, prievartinis perjungimas ir svertinės sąžiningos eilutės (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: laiko ratas, miego ir laukimo pranešimo primityvai, periodinis laikmatis, vietoje perinstaliuojamas `TimerSlot`, 1 Hz atgavimo kabliukas (`ReclaimSlot`) ir pažadinimo po pabudimo kabliukas.
- `src/blocking.rs`: pagal poreikį kuriamas, tuščios būsenos išeinantis blokuojamų gijų baseinas (tik `std`).
- `src/blocking_job.rs`: blokuojamų užduočių tipų ištrynimo vienetas, rezultato vienos vertės lizdas ir `BlockingHandle` (tik `std`).
- `src/stack.rs`: darbinio gijos steko apatinės ribos apskaičiavimas (`worker_stack_byte`, tik `std`).
- `src/exec/`: vykdytojo ciklas, sistemos laikrodis ir uždarymo tvarka.
- `src/step.rs`: negblokuojamas vieno žingsnio variklio tiltas, skirtas priimančiosios sistemos įvykių ciklui (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: trijų būsenų branduolio miego briaunos valdymas `CoreState` ir tiesioginė pažadinimo rankena be atominių operacijų `TaskWakeRef`.
- `src/ui_wake.rs`: tarp gijų briaunų sujungiantis priimančiosios sistemos UI pažadinimo tiltas `UiWakeBridge`.
- `src/join.rs`: užduočių prijungimo rankenos ir rezultatų plėtra.
- `src/comb.rs`: nulinio paskirstymo `join`, `try_join`, `select` ir `Either`.
- `src/error.rs`: užduočių nesėkmės priežastys.
- `examples/exec_loop.rs`: išsamus demonstravimas: išvestinių užduočių paleidimas, pasitraukimas, laikmatis, blokavimas ir valymas uždarymo metu.

## Naudojimas ir sąsajos

```rust
//! Deterministiniame mock pavarde varomas `Executor`: užduočių derivacija,
//! bendradarbiško praleidimas, laukimas `sleep`, `interval` ir `timeout`, atkrovi
//! blokavimo uždarosio, 1 Hz surinkimo kabliuko registracija, bei demonstracija
//! kaip vykdytojo ištrijimo metu foninės užduotys anuluojamos.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Skaito gautų surinkimo žingsnių kiekį.
struct TickHook {
  /// Gautų žingsnių skaičius.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Laiko jį, kai „future" apleistas, nustato ženkliuką.
struct DropProbe {
  /// Ženkliukas, dalinamas su pagrindine gyva.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstracijos surenkamos reikšmės.
struct Summary {
  /// Derivuotos užduoties išvestis, perskaityta per `JoinResultExt`.
  joined: u32,
  /// Per laisvą įėjimą derivuotos užduoties išvestis.
  nested: u32,
  /// Atkrovi blokavimo uždarosio išvestis.
  offloaded: u32,
  /// Šaknės „future" miego metu gautų surinkimo žingsnių skaičius.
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
    // Derivuota užduotis prieš išvesties pagamimą tris kartus praleidžia.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Laisvas įėjimas rodo į šios gyvos įėjimo kontekstą.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokavimo uždaras branduolio išorėje vykdomas, rezultatas grąžinamas per ciklą.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Kiekvienas ciklas vienas žingsnis, tie patys 4 KB laiko ratas teikia.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Vidinis „sleep" viršija galiojimo laiką, todėl lenktynės pirmiausia baigiamos per terminą.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Anuliuota užduotis praneša apie anulavimą, o ne grąžinamą reikšmę.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simuliacinio laikrodžio perėjus per intervalą, 1 Hz kabliukas traukiamas.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Foninė užduotis sustingdžiuoja čia; vykdytojo palikimas ją anuliuoja.
    // Probe „future" sugavus, nepatiktą užduotį vis tiek paleis.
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

Išsamią demonstraciją, vykdomą deterministiniame testavimo posistemyje, žr. `examples/exec_loop.rs`.

## Sąsajos

### Vykdytojas

`Executor<D, C = SystemClock>` pagal nutylėjimą, naudojant `std`, susieja sistemos laikmatį su vieno branduolio kontekstu ir vienu varikliu; be sistemos `not(feature = "std")` sistemos laikmatis nėra, todėl `Executor<D, C>` privalo aiškiai nurodyti laikmatį. Viena generinė implementacija palaiko abu konfigūravimus, o ciklo ir užvėrimo seką reikia parašyti tik vieną kartą.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: atitinkamai kuria instanciją su sistemos laikmatiu (pagal nutylėjimą arba nurodytu ratavimo intervalu), pačiu variklio laikmatiu arba bet kuriuo laikmatiu; `new` ir `with_tick_ns` prieinami tik naudojant `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: grąžina variklį, branduolio kontekstą, ciklo pažadinimo rankeną, patenka į kontekstą arba gauna šio branduolio `CoreState` miego briaunos valdymą.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: sukuria užduotį numatytojoje grupėje arba nurodytoje `SchedGroup` ir nustato arba perskaito planavimo grupės dalį.
- `spawn_blocking`, `set_blocking_cfg`: pateikia blokuojamą uždarąją funkciją ir prieš kuriant baseiną nustato jo konfigūraciją; abu egzistuoja tik naudojant `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: įdiegia arba perskaito apklausos biudžetą; `PollBudget` skirstomas į bendradarbiaujančių užduočių biudžetą ir naudotojo režimo užimtų apklausų biudžetą, `from_mode` susieja `PollMode::BusyPoll` su saviukos langu, neviršijančiu `MAX_BUSY_POLL_US` (50 µs), o kitos laukimo strategijos išlaiko pertraukimų biudžetą; `set_backoff_from_profile` įrašo aparatinės įrangos profilio saviukos ir pasidavimo gylį į pasaulinę pasitraukimo konfigūraciją.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: prideda arba pašalina 1 Hz atgavimo kabliuką arba pažadinimo grąžinimo skambutį, suveikiantį pasibaigus blokuojamajam laukimui.
- `set_ui_wake`, `clear_ui_wake`: įdiegia arba pašalina `UiWakeBridge`, kad nuotolinis pažadinimas suaktyvintų priimančiosios sistemos UI įvykių ciklą, ir automatiškai perinstaliuoja briaunos fiksatorius kiekvieno `poll_step` pradžioje.
- „block_on": varomas šaknies „future". Kiekviename rate pirmiausia išvalomi tarpu-branduoliniai čekiai, stumiamas laiko ratas ir surinkimo žingsnis, atliekamas vienas bendradarbiškumo biudžetas; vieno branduolio greitas kelias, kai vietinė eilė, laukiantys čekiai arba šaknies žadinimas dar turi darbo, tiesiog perkelia į kitą ratą, tik visoms trim buvus tuščias – laukia. Be laiko ir kai pavaros „has_dirty_reclaim()" yra „false", perduodama „None" neišeinančiai blokavimui, kitaip laukiama ribotai pagal artimiausią terminą. Vietinės tuščios eilės patikra skaito tik ilgio skaičių, paruoštojo žiedo neskenuoja. Laiko rato rate be terminų, be surinkimo kabliuko ir kai pavaža nešvari – praleidžiamas laiko skaitymas, skaitymas lieka paskutinio stūmimo vietoje; vėliau prijungti santykiniai terminai ir cikliniai žingsniai pirmiausia per laikrodį atnaujina tą skaitymą, tada išverčia į absoliutų laiką. Savos pavaros „future" viduje reentrantinis kvietimas baigiamas tiesiogine klaida.
- `poll_step`: negblokuojamai atlieka vietinio biudžeto ciklą ir surenka I/O rezultatus; griežtai naudoja `Duration::ZERO`, neužblokuodamas kviečiančiosios gijos, ir grąžina `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`, kad priimančiosios sistemos UI įvykių ciklas suplanuotų kitą planavimą.
- Įgyvendina `Clock` ir `LocalSpawn`; naikinimo metu fiksuota tvarka uždaromas signalas, atšaukiamos užduotys, laukiama darbo gijų užbaigimo ir atlaisvinama tvarkyklė.

„SystemClock" su „Instant" kaip pradžia, skaitymas vieningais nanosekundėmis, neįskaičiuojant sistemos miego laiko, teikiamas tik „std" aplinkoje. Švariame platformoje kvietėjas per „with_clock" perduoda savo „Clock".

### Branduolio kontekstas ir užduotys

`CoreContext` valdo pasiruošusiųjų eilę, aktyvių užduočių lentelę, laiko ratą, tarpbranduolinių kvitų gautųjų dėžutę ir blokavimo telkinį.

- `new`, `with_now_ns`: sukuria kontekstą su nuliniu arba nurodytu laiko rodmeniu.
- `enter`: patenka į kontekstą iki `CoreGuard` destrukcijos; `spawn` ir `spawn_in` sukuria užduotį numatytojoje arba nurodytoje grupėje; `set_group_share` ir `group_share` skaito arba rašo grupės dalį.
- `drive_budget`, `drive_until_idle`, `drain_remote`: vykdo vieną kooperatyvinio biudžeto ratą, dirba iki neveiklumo arba apdoroja tik nuotolinius kvitus.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: perkelia ir peržiūri laiko juostą; `next_deadline_ns` perskaito talpykloje laikomą vertę, atnaujinamą kiekvieną kartą prijungus, atšaukus arba perkeliant laiką, o pats skaitymas nepriskolina laiko rato.
- `next_slab_reclaim_ns`: kitas 1 Hz intervalas, kai tuščios užduočių lizdo vietos atgaunamos; grąžinamas tik esant talpykloje esančių blokų; kai vertė jau pasiekė `u64::MAX` ir pridėjus dar vieną intervalą įvyksta perpildymas, grąžinama `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` egzistuoja tik naudojant `std`.

Paruoštų eilę valdo `CoreContext::drive_budget` ir `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ir `clear` yra kodo rinkinio vidinės išdėstymo detalės. `drive_budget` grąžina `DriveStat { polled, has_more }`. `COOP_BUDGET` yra viešas bendradarbiavimo biudžetas; žiedo talpa, LIFO nuoseklių paėmimų riba ir fiksuota forma yra kodo rinkinio vidiniai išdėstymo konstantai, kurie nėra pavadinami iš išorės.

- laisvieji įėjimai: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` skirti užduotims paleisti einamajame kontekste ir grupės svoriui peržiūrėti arba koreguoti.
- Bendradarbiavimo atidavimas ir preempcija: `yield_now` grąžina `YieldNow`, atiduodant valdymą vieną kartą ir perduodant pertvarkymą FIFO pusei; `maybe_yield` grąžina `MaybeYield`, atiduodant valdymą tik pasibaigus laiko juostai; `need_preempt`, `preempt_slice_ns` ir `set_preempt_slice_ns` skaito bei konfigūruoja kiekvieno branduolio bendradarbiavimo laiko juostą (numatytoji – `DEFAULT_PREEMPT_SLICE_NS`).
- Sverbiniai eiliavimo grupės: `SchedGroup` (apimanti `DEFAULT`, `from_raw`, `as_u8` ir `index`) žymi grupės numerį, viršutinė riba – `MAX_SCHED_GROUP`, numatytoji svoriai – `DEFAULT_SHARE`.
- Nulinio paskirstymo kombinatoriai: `join`, `try_join`, `select` ir `Either` kviečiančiojo krūvoje su fiksuotu operandų skaičiumi vykdo lygiagretų apklausimą arba lenktynes.
- Užduočių rankenos: `RawTask` suteikia užduočių lygmens eiliavimą, atšaukimą, pažadinimą ir prijungimą; `TaskSched` yra užduoties nešamas eiliuotojo susitarimas, `TaskHdr` – fiksuoto 56 baitų dydžio užduoties antraštis, o `current_owner_id` grąžina dabartinės gijos savininko numerį.

Laukiančią „JoinHandle<T>" sujungimo užduotį baigimo pranešimas išdėsto į FIFO galą, o ne į artimiausią žadinimo vietą: tik ką baigtos užduoties vieningojo lygio užduotys paprastai baigiasi tame pat rate, pirmiau paleidus sujungimo pusę tik dar kartą ją blokavo. „JoinHandle<T>" įgyvendina „Future<Output = ExecResult<T>>"; „std" aplinkoje šis alias yra „io::Result<T>", švariame platformoje – nesusijęs su priskirtimis „hio_trait::IoResult<T>"; teikia „is_finished", „cancel", „detach" ir „abort". „JoinResultExt" rezultate teikia „exec_error", „is_cancelled", „is_panicked" ir „unwrap_or_cancel", leidžiant anulavimą ir paniką atskirti.

### Laikmačiai

`TimerWheel` yra keturių lygių bitų vaizdinio rato laikmatis; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` apima prijungimą, atšaukimą, pažengimą ir užklausas; `SLOT_CNT` ir `WHEEL_SPAN` yra kodo rinkinio vidiniai išdėstymo konstantai, `NS_PER_TICK` yra viešas numatytasis intervalas, o `NS_PER_TICK_NZ` — jo `NonZeroU64` forma, naudojama intervalo konstruktoriui; `tick_ns` ir `span_ns` praneša apie veikimo momento intervalą ir ilgiausią galimą laikotarpį. `WHEEL_SPAN` visada skaičiuojamas intervalais (2²⁴ kartų), todėl `span_ns = WHEEL_SPAN × tick_ns`: numatytasis 1 ms atitinka maždaug 4,7 valandos, 250 µs — maždaug 70 minučių, o 125 µs — maždaug 35 minutes.

`sleep` ir `sleep_until` grąžina `Sleep`, kuriame įterptas `TimerNode`, neskirdami atminties; mazgas inicializuojamas vietoje per pirmąją apklausą, todėl vidinis future yra paruoštas, o niekada neapklausiamas `Timeout` tik įrašo galiojimo pabaigos aprašymą ir nemato mazgo, `node` prieš pirmąją apklausą grąžina `None`. `timeout` ir `timeout_at` grąžina `Timeout<F>`, o pasibaigus laikui praneša `Elapsed`; `interval` grąžina `Interval`, kurio `tick` žengia periodiniu intervalu ir praleidžia susikaupusius žingsnius. `Deadline` priima `Instant` (tik `std`) arba nanosekundžių reikšmę. `TimerSlot` – tai pakartotinai naudojamas laikmačio lizdas, kurį galima vietoje pakartotinai `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` ir `poll_elapsed`, o pakartotinai nustatant tą pačią galiojimo pabaigą atliekama tuščia operacija.

`now_ns`, `now_ms`, `try_now_ns` ir `try_now_ms` nuskaito einamojo konteksto monotoniškąjį laikrodį; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` ir `try_set_wall_clock_us` (tik `std`) skaito bei rašo į tingiai kalibruojamą Unix sieninį laikrodį.

`register_reclaim`, `try_register_reclaim` ir `unregister_reclaim` valdo einamojo konteksto 1 Hz atgavimo kabliukus, kurių periodas yra `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` praneša vieno žingsnio metu suaktyvintų mazgų ir atliktų kabliukų skaičių. `ReclaimId` fiksuoja savininko kontekstą bei lizdo raktą su karta ir yra `!Send`; `ReclaimSlot` priimančiojoje struktūroje per RAII valdo idempotentinį registravimą ir destrukcinį atšaukimą. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` ir `WakeHookId` valdo mažos sąnaudų grįžimus, vykdomus iškart grįžus iš branduolio blokavimo.

`WeakReclaim<T>` registruoja nusileidus `Rc<T>` į silpną nurodymą; atkūrimo taktas nepratęsia savininko gyvavimo: kiekviename takte bandomas atlikti tik vienas atnaujinimas, kai savininkas jau paleistas, tai tampa tuščiu veiksmu, `is_alive` ir `has_reclaim` abu grąžina `false`, o tuščio ciklo laukimas pagal tai sustingsta amžinai. `new` apsupina savininką, `is_alive` tiesiogiai tikrina gyvybingumą.

Laikrodžiui pasiekus `u64::MAX`, kito žingsnio nebėra: atgavimo galiojimo pabaigos užklausa grąžina `None`, suaktyvinimas taip pat apdorojamas kaip be galiojimo pabaigos, todėl ciklas neperjungia tuščio laiko į nulį, o kabliukai nevykdomi kiekviename cikle.

### Blokavimo telkinys

Blokavimo baseinas bendruoju yra „std" savybės po. „BlockingPool" pirmą darbo gyvą sukuria tik pirmojo „spawn" metu; gyva, laisva ilgiau nei „idle_timeout", pati išeina.

- `new(cfg)`, `with_wake(cfg, wake)`: pagal konfigūraciją sukuriamas baseinas, antrasis įtraukia ciklo pabudinimo šaltinį.
- `spawn`: pateikia uždarymą ir grąžina `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: leidžia stebėti skaitiklius arba išjungti telkinį.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: numatytasis gijų skaičiaus ribojimas – `DEFAULT_MAX_THREAD`, numatytasis neaktyvumo laikas – `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` yra kabliukas, vykdomas kiekvienoje darbo gijoje prieš pirmąją užduotį, pagal numatymą atliekantis tuščią operaciją, o platforma jį gali naudoti efektyvumo branduolių pririšimui arba foninės QoS nustatymui.
- `BlockingHandle` įgyvendina `Future<Output = io::Result<R>>`, teikia `is_finished`, `cancel` ir `abort`; sunaikinus rankenėlę užduotis atšaukiama.
- `spawn_blocking`, `try_spawn_blocking` ir `worker_stack_byte`: pateikia uždarą funkciją einamajam kontekstui arba apskaičiuoja darbo gijų krūvos apatinę ribą (mažiausiai 8 MiB, atsižvelgiant į `RUST_MIN_STACK`).

### Tarpbranduoliniai pažadinimai ir klaidos

- `WakeDrainQueue` ir `WakeReturn`: `WakeDrainQueue` – savininko gijos pusėje esanti bilietų pašto dėžutė, o `set_remote_wake` – ciklinio pažadinimo šaltinio įrengimas; `WakeReturn` – nuotolinei gijai perduodama gamintojo rankena. Tarp branduolių bilietai tiesiogiai patenka į užduoties įrašo pašto dėžutės rodyklę – be jokių registrų ir spynų; pašto dėžutė pernaudojama pagal kartą, kartai nesutampantys bilietai grąžinami siuntėjui, o kontekstui sunaikinus – grįžta į proceso vidinę pernaudos baseiną.
- `CoreState` ir `TaskWakeRef`: `CoreState` – tarp gijų miego pakopos vartų valdymo apvalkalas, eksportuojantis keturias būsenos konstantas: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ir `CORE_PENDING`; `TaskWakeRef` – 8 baitų, nulinio atominio, tiesioginio pažadinimo rankena; savininko gijoje konstruojama, pažadinama ir atlaisvinama – visos operacijos nulinio atominio.
- `UiWakeBridge`: aplink platformos `UiWakeAdapter` sujungia tarp gijų pažadinimo signalus ir teikia `new`, `adapter`, `is_armed` bei `rearm_latch`.
- `BareCoreTlsSlot` ir `register_bare_tls_hook`: teikiami tik esant `not(feature = "std")`; skirti plikos sistemos platformoje paskelbti kiekvienam branduoliui priskirtą statinį lizdą ir grįžtamąjį skambutį.
- `ExecError`：skiriama užduoties nutraukimui, užduoties sutrikimui, vykdytojo trūkumui ir vykdytojo uždarymui; naudojant `std` konvertuojama į `std::io::Error`, o tiesiogiai valdomoje aparatinėje įrangoje – į `hio_trait::IoError`, be to, konkreti priežastis koduojama pradinio sistemos klaidos kodo lauke, todėl `JoinResultExt` vis dar gali atskirti nutraukimą nuo sutrikimo. `TaskWakeRef` išlaiko 8 baitų nulinį atominį rankeną, o `TaskHdr` – 56 baitus; abiejų dydžius užtikrina kompiliacijos metu vykdomas `assert_size!`.

## Našumo vertinimo detalės

${ ./bench/detail.md }
