# hio_exec

Jedro jedrnega razporejanja v hio. En operacijski sistemski nit izključno zasede eno jedro izvajanja; naloge, vrsta pripravljenih, koleso časa in blokirajoči povrtinec so izključna lastnost tega nita. Vroča pot razporejanja ne uporablja ključavnic in ne izdaja atomskih ukazov.

Zgornji plasti ponuja tri stvari: ustvarjanje in budenje nalog, budenje nalog po roku in posredovanje blokirajočih klicev nitim zunaj jedra. Dogodki dokončanja vstopijo iz gonila kličočega, zato isto jedro teče tako na gonilih pravih platform kot na backendih za deterministična testiranja v spominu.

## Ocena zmogljivosti

${ ./bench.md }

## Glavne lastnosti

- Pristransko referenčno štetje: glava naloge velikosti 56 B na lastniški niti uporablja navaden števec; le razmnoženi buditelji, ki prečkajo jedra, uporabljajo oddaljeni števec; lokalno budenje, razmnoževanje in sproščanje so navadni branji in pisanji.
- Stranicirane naloge v slotih: pet velikostnih razredov od 128 do 2048 B se iz 16-KiB strani razdeli v bloke, poravnane na 16 B; vsako jedro v predpomnilniku hrani proste bloke, vroče poti za ustvarjanje in dokončanje ne izdajajo atomskih ukazov, naslovi med trajanjem naloge ostanejo nespremenjeni; ko se vrnijo vsi bloki cele strani, se stran neposredno odda globalnemu dodeljevalniku; velikostni razred, ki ni bil uporabljen cel 1-Hz utrip, tudi vrne predpomnjene bloke v stran, tako da prazna jedra ne držijo pomnilnika dolgotrajno. Futures s poravnavo nad 16 B se preusmerijo na ločeno dodeljevanje v skladišču.
- Prebujenje korena brez atomskih ukazov: budilec korenskega futureja v `block_on` števec referenc in bit prebujenja shranjuje v običajne celice lastnige nite; lokalno prebujenje, kloniranje in sproščanje ne izdajajo atomskih ukazov; samo budilec, kloniran v drugo nit, se povrhv v močno referenco in prek atomskega polja obvešča zanko. Prekledno prebujenje se pošlje prek kljuka brez ključavnic, da se ne bi za vsak prebujanje uporabljala ključavnica; ob signalu za zapiranje najprej počakamo, da konča v-teku vmesno prekledno obveščanje, nato preostale lokalne reference pretvorimo v številec močnih referenc; zamudni budilec reši zadnja nit, ki ga sprosti.
- En sam vstop v zanko: izvajalec v vsakem krogu opravi le en vstop v kontekst; boni za prebujenje, napredovanje časa in poganjanje nalog ponovno uporabijo isto stanje vstopa; krog brez časovalnika vsakih 64 krogov leno vzorči povrnjeno uro; prazni ali izključno lokalni zanki ne pokličejo ure v vsakem krogu.
- Prilagodljivo vrtenje, poganjano z daljinskim prebujenjem: pavza se ponovno nastavi na `SHORT_SPIN_CNT` le takrat, ko so boni res prekledno vračeni ali ko korenski future zazna daljinsko prebujenje; vsako vrtenje, ki ni čakalo dela, se polovi. Čisti enojederni I/O zanki zato nima vrtenja pred vstopom v jedro, ob izbru daljinskega proizvajalca pa ugrabijo neposredno naslednje prebujenje.
- Naloge ne nosijo referenc: naloge, ustvarjene prek jedrnega konteksta, zabeležijo le številko konteksta, kazalec na vhodno mapo in generacijo; ustvarjanje in sproščanje sta vsak enkrat manj štetja referenc; prekledni boni padejo neposredno v to vhodno mapo, brez iskanja po globalnem imeniku. Vhodna mapa se ponovno uporablja po generacijah; potrošeni boni se vrnejo pošiljalcu, zato zamudni budilec ne bo pisan v nov kontekst.
- Pripravljalna vrsta brez dodeljevanja: 2 KB fiksni prstan stalno prebiva v L1 predpomnilniku; poleg njega pa en zasedek za nedavno zbudene in invazivna veriga za preliv, ki ponovno uporablja polja glave naloge; ko vrh nazaduje, vrsta povrne svojo fiksno zasedbo.
- Konstantnočasovni časovnik: štirinivojsko časovno kolo s 64 režami bitovskega matrika skupaj zavzame 4 KB; naslednji rok se enkrat izračuna z vrtenjem bitovskega matrika in štetjem končnih ničel, vse prazne reže pa se preskočijo; poleg tega je na voljo neodvisen `TimerSlot`, ki ga je mogoče na mestu ponovno namestiti ali preklicati. `with_tick_ns` lahko časovno oznako spremeni na 250 µs ali 500 µs, pri čemer štirinivojska razporeditev s 64 režami in zasedba 4 KB ostajata nespremenjeni, predstaviteljna dolžina v enem polnem krogu pa se skrajša s krajšanjem oznake; rok podčasovne oznake sledi natančni nanosekundni hitri poti, dokler rok ni dosežen, se seznam ne premika, ob prehodu med ravnmi pa se celoten seznam rokanih elementov množično prerazporedi, znotraj iste reže pa se ohrani vrstni red FIFO. Množični preklic izvede en sam ponovni izračun šele po odstranitvi trenutno najmanjše vrednosti, s čimer se prepreči ponovno pregledovanje vsakega elementa.
- Leni stenski urar in kljukice po prebujanju: `now_ns` / `now_ms` bereta monotono uro, ki jo izvajalec predpomni v vsakem krogu, `wall_clock_us` / `wall_clock_ms` pa z leno kalibracijo preprečujeta pogoste sistemske klice `clock_gettime`; `register_wake_hook` omogoča, da se skupine povezav ali stanjske strojne registrirajo nizkooddatne povratne klice po vrnitvi iz jedrnega prebujanja glede na generacijo.
- Uravnoteženo razporejanje po skupinah: pomožne skupine razporejanja izbirajo element z najmanjšim skaliranim virtualnim časom delovanja; pretvorbo deležev nadomešča vnaprej izračunana fiksnotočkovna inverzna vrednost, zato je za obračun dovoljena ena operacija množenja in seštevanja ter eno premikanje v desno, brez celoštevilčne delitve; pri vsakem izpraševanju se obračun opravi glede na razliko stenske ure, pri čemer je zgornja meja enega obračuna sodelovalni rez; čas, ko operacijski sistem odvzame jedrski vlak, se ne prišteje odvzeti skupini; tudi resnično blokiranje znotraj `poll` se upošteva kot le en rez, saj je blokiranje že zasedlo celotno jedro, blokirane naloge pa bi morale biti dodeljene blokirni skupini; jedra, ki nikoli niso uporabila pomožnih skupin, povsem preskočijo ponovno nastavitev v stanju brezdelnosti.
- Povrnitev praznega pomnilnika: 1-Hz kljuka za povrnitev napreduje s zanko; tabela slotov, predpomnilniški bazen ali gonilnik s tem lahko vrnejo prazen fizični pomnilnik, brez namenskih časovnih nalog; kljuke so shranjene v gosti tabeli slotov z generacijo, odjava in preverjanje aktivnosti sta konstantnega časa; slika utripa ponovno uporablja isti odsek, v stabilnem delovanju se ne dodeljuje nič novega; prazni velikostni razredi tabela nalog v slotih so prav tako pripeti na ta utrip in naslednji čas povrnjenja se vključi v omejitev pavze le, ko res obstajajo predpomnjeni bloki.
- Len zagon blokirajočega povrtinca: prva blokirajoča naloga ustvari delavski nit; po praznem čakanju nit same od sebe odstopi; jedra, ki niso uporabljala blokirajočih zmogljivosti, ne puščajo ostankov nitij; rezultat se vrne prek kanala brez ključavnic s samo eno vrednostjo, čakajoča stran ob poliranju ne uporablja ključavnic; preklic in zapiranje povrtinca se pretvorita v izrecno napako.
- Uraden zaklep: izvajalek najprej zapre korenito budenje, nato prekliče aktivne naloge, počisti časovna kolesa, združi delavske niti in na koncu sprosti gonilo; zamudna bujenja zadenejo le že zaprt signal.
- Dvojna steza `no_std` + `alloc`: privzeta `std` lastnost ponuja sistemsko uro, blokirajoči povrtinec nitij in pretvorbo napak standardne knjižnice; po izklopu privzetih lastnosti jedro razporejanja, koleso časa in vhod za bone v celoti prevedejo; lokalno stanje prevzame enoten vmesnik za slot; na goli plošci je mogoče z `register_bare_tls_hook` registrirati povratni klic »trenutna številka jedra + kazalec na jedrni slot«, če ni registriranega, pa se usede v zgrajen statični slot jedra 0.

## Postavitev datotek

- `src/lib.rs`: pregled na ravni paketa in izvoz javnih vmesnikov.
- `src/task/`: glave nalog, pristranski števci referenc, stanjske strojne in izvirne ročice nalog.
- `src/slab.rs`: predpomnjenje rež nalog po velikostnih razredih na vsakem jedru, razdelitev na bloke velikosti 16 KiB in ponovna uporaba na ravni strani.
- `src/tls.rs`: enotne reže za lokalna stanja jeder, lokalna stanja gostiteljskih vlaken in povratni klici za reže v surovem načinu.
- `src/cold_mutex.rs`: vzajemno izključevanje na hladni poti: gostiteljski `Mutex` ali enobajtna samovrteča ključavnica v surovem načinu.
- `src/portable.rs`: omejevanje panike, prekinitev ob prelivu števca referenc in vračilo po odpovedi.
- `src/waker.rs`: dvo-potna tabela prebujanj, izposojeni prebujalci in poštni nabiralniki za vozovnice med jedri.
- `src/queue/`: krog pripravljenih nalog, seznam prelivov, sodelovalna kvota in konteksti jeder.
- `src/sched/`: časovno deljena sodelujoča prekinljivost in uravnotežena poštna vrsta z utežmi (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: časovno kolo, primitivi za spanje in časovno omejitev, periodično urjenje, na mestu ponovno namestljiv `TimerSlot`, kavelj za ponovno uporabo pri 1 Hz (`ReclaimSlot`) in kavelj po prebujenju.
- `src/blocking.rs`: blokirna skupina vlaken, ki se ustvari po potrebi in se ob brezdelnosti zapre (samo `std`).
- `src/blocking_job.rs`: enota za brisanje tipa blokiranih opravil, enovredni reži za rezultat in `BlockingHandle` (samo `std`).
- `src/stack.rs`: izračun spodnje meje sloja delovnega vlakna (`worker_stack_byte`, samo `std`).
- `src/exec/`: cikel izvajalca, sistemska ura in zaporedje zapiranja.
- `src/step.rs`: neblokirajoč most za enokorakno poganjanje, namenjen gostiteljevemu ciklu dogodkov (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` z robnim krmiljenjem v tristopenjskem jedrnem spanju in `TaskWakeRef`, ročaj za neposredno prebujenje brez atomskih operacij.
- `src/ui_wake.rs`: most `UiWakeBridge` za prebujenje gostiteljskega uporabniškega vmesnika med vlakni z združevanjem robov.
- `src/join.rs`: ročice za povezovanje nalog in razširitve rezultatov.
- `src/comb.rs`: `join`, `try_join`, `select` in `Either` brez alokacij.
- `src/error.rs`: vzroki neuspeha nalog.
- `examples/exec_loop.rs`: celoten prikaz: ustvarjanje podnalog, odpoved, časovno merjenje, blokiranje in čiščenje ob zapiranju.

## Uporaba in vmesnik

```rust
//! Poganja enega `Executor`a na determinističnem mock koncu: ustvarjanje nalog,
//! sodelavna predaja, čakanje na sleep, interval in timeout, raztovarjanje
//! enega blokirajočega zapora, namestitev 1-Hz kljuke za povrnitev ter prikaz
//! preklica ozadjskih nalog ob razgradnji izvajalca.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Štetje prejetih utripov za povrnitev.
struct TickHook {
  /// Število prejetih utripov.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Postavi zastavico, ko se ovržemo future, ki ga drži.
struct DropProbe {
  /// Zastavica, skupna z glavno nito.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Prikaz zbranih vrednosti.
struct Summary {
  /// Izhod ustvarjene naloge, bran prek `JoinResultExt`.
  joined: u32,
  /// Izhod naloge, ustvarjene prek proste vstopne točke.
  nested: u32,
  /// Izhod raztovarjenega blokirajočega zapora.
  offloaded: u32,
  /// Število prejetih utripov za povrnitev med spanjem korenskega futureja.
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
    // Ustvarjena naloga trikrat predaja pred dajo vrednosti.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Prosta vstopna točka kaže na kontekst, v katerem je vstopila ta nit.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokirajoči zapor se izvaja izven jedra, rezultat pa se prek zanke vrne.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eden utrip na obdobje, zagotovljen s istimi 4 KB kolesom časa.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Notranji sleep preseže rok, zato tekmovanje prvo poteče.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Preklicena naloga poroča o preklicu, ne o vračeni vrednosti.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Po prestopu enega presledka s simulirano uro se sproži 1-Hz kljuka.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Ozadjska naloga pavzi tukaj; odvrž izvajalca jo prekliče.
    // Sondo ugrabi future, zato tudi naloge, ki niso bile polirane, jo odvržejo.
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

Celoten prikaz je v `examples/exec_loop.rs`, zaženen na backendu za deterministična testiranja.

## Vmesnik

### Izvajalek

`Executor<D, C = SystemClock>` se v `std` privzeto poveže s sistemsko uro in združi kontekst enega jedra z gonilnikom; brez strojne opreme (`not(feature = "std")`) sistemske ure ni, zato mora `Executor<D, C>` eksplicitno navesti tip ure. Ena generična implementacija podpira obe vrsti izdelave, zaporedje cikla in izklopa pa je zapisano le enkrat.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: ustvarjanje s sistemsko uro (privzeto ali z določenim korakom kolesa), z uro samega gonilnika ali s poljubno uro; `new` in `with_tick_ns` sta na voljo samo v `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: pridobitev gonilnika, jedrskega konteksta, ročaja za prebujenje cikla, vstop v kontekst ali pridobitev robnega krmiljenja spanja `CoreState` tega jedra.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: ustvarjanje opravil v privzeti ali določeni `SchedGroup` ter nastavitev oziroma branje deleža časovne skupine.
- `spawn_blocking`, `set_blocking_cfg`: oddaja blokirajočega zaprtja in nastavitev njegove konfiguracije pred ustvarjanjem skladišča; oba sta na voljo samo v `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: namestitev ali branje proračuna za vpraševanje; `PollBudget` razdeljen na proračun za sodelovalne naloge in proračun za zasedeno vpraševanje v uporabniškem prostoru, `from_mode` preslika `PollMode::BusyPoll` v vrtljivo okno, ki ne presega `MAX_BUSY_POLL_US` (50 µs), preostale strategije čakanja pa ohranijo proračun prekinitve; `set_backoff_from_profile` zapiše globino vrtljaja in globino odstopanja iz strojne profile v globalno konfiguracijo umika.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: dodajanje ali odstranjevanje kaveljev za ponovno pridobivanje pri 1 Hz oziroma povratnih klicev za prebujanje, ki se sprožijo po vrnitvi iz blokiranega čakanja.
- `set_ui_wake`, `clear_ui_wake`: namestitev ali odstranitev `UiWakeBridge`, ki ob oddaljenem prebujanju združi sprožitev gostiteljskega UI cikla dogodkov in ob začetku vsakega `poll_step` samodejno znova namesti robni zaklep.
- `block_on`: poganja korenski future. Vsak krog najprej počisti prekledne bone, napreduje koleso časa in utrip za povrnitev, izvede en krog sodelavskega proračuna; enojederna hitra pot takoj vstopi v naslednji krog, ko ima lokalna vrsta, obdelava bone ali prebujenje korena še delo – čaka le, ko so vsi trije prazni. Brez časovnikov in ko gonilec `has_dirty_reclaim()` vrne lažno, se preda `None` za neomejeno blokiranje, sicer omejeno čakanje do najbližjega roka. Presoja prazne lokalne vrste bere le številec dolžine, ne raziskuje prstana pripravljenih. Krog kolesa časa brez rok, brez kljuk za povrnitev in čistega gonilca preskoči branje ure, odčitek ostane na zadnjem napredovanem položaju; relativni roki in periodični utripi, nameščeni pozneje, najprej s uro osvežijo ta odčitek, nato ga razrešijo v absolutni čas. Ponovni vstop v lastno poganjan futureja povzroči neposredno napako.
- `poll_step`: na neblokiran način izvede eno krog lokalnega proračuna, pri čemer pobiranje I/O strogo uporabi `Duration::ZERO`, da ne blokira kličoče niti, in vrne `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`, da gostiteljski UI cikel dogodkov določi naslednjo razporeditev.
- Ureali `Clock` in `LocalSpawn`; razgraditelj po fiksni vrstni redu zapre signale, prekliče naloge, združi delavske niti in sprosti gonilo.

`SystemClock` ima izhodišče v `Instant`, odčitek v monotonih nano-sekundah, izključi čas sistema v stanju spanja, na voljo samo pod `std`. Na goli plošci klicevnik prek `with_clock` vnese svojo `Clock`.

### Jedrski kontekst in naloge

`CoreContext` nosi pripravljalno vrsto, tabelo aktivnih nalog, časovno kolo, prekjedrski listkovni prejemni predal in bazo za blokiranje.

- `new`, `with_now_ns`: ustvari od nič ali z dano meritvijo.
- `enter`: vstopi v kontekst do uničenja `CoreGuard`; `spawn` in `spawn_in` izpeljeta nalogo v privzeti ali določeni skupini; `set_group_share` in `group_share` brata oziroma zapišeta skupinski delež.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvede en krog sodelovalnega proračuna, teče do pripravljenosti ali obdela samo oddaljene listke.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: napredovanje in poizvedovanje po časovnici; `next_deadline_ns` bere predpomnjik, osvežen ob vsakem priklopu, preklicu in napredovanju, sama poizvedba pa ne izposoja časovnega kolesa.
- `next_slab_reclaim_ns`: naslednji 1 Hz utrip za ponovno pridobivanje prostih mest nalog, vrne se le, če so na voljo predpomnjeni bloki; ko izčitek doseže `u64::MAX` in bi dodaten utrip povzročil prekomerno, vrne `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` obstajajo le v `std`.

Krog pripravljenih nalog poganjata `CoreContext::drive_budget` in `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` in `clear` so notranje podrobnosti zasnove knjižnice. `drive_budget` vrača `DriveStat { polled, has_more }`. `COOP_BUDGET` je javno dostopna sodelovalna kvota; zmogljivost kroga, zgornja meja zaporednih odvzemov pri LIFO in fiksne oblike so notranje konstante zasnove knjižnice in niso poimenovane zunaj nje.

- Prosti vhodi: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` so namenjeni razporejanju nalog v trenutno vstopljenem kontekstu ter poizvedovanju o skupinski teži ali njeno prilagajanju.
- Sodelovalno odstopanje in prednost: `yield_now` vrne `YieldNow`, s čimer enkrat odstopi in ponovno razporejanje prepusti FIFO-koncu; `maybe_yield` vrne `MaybeYield` in odstopi le, ko se časovni rez izčrpa; `need_preempt`, `preempt_slice_ns` in `set_preempt_slice_ns` preberejo in nastavijo sodelovalni časovni rez na jedro (privzeto `DEFAULT_PREEMPT_SLICE_NS`).
- Težene skupine razporejanja: `SchedGroup` (vključno s `DEFAULT`, `from_raw`, `as_u8` in `index`) označuje številko skupine; zgornja meja je `MAX_SCHED_GROUP`, privzeta teža pa `DEFAULT_SHARE`.
- Kombinatorji brez alokacije: `join`, `try_join`, `select` in `Either` na klicniški skladbi vzporedno anketirajo ali tekmujejo s fiksnim številom operandov.
- Ročice opravil: `RawTask` zagotavlja razporejanje, preklic, prebujanje in povezovanje na ravni opravila; `TaskSched` je pogodba razporejalnika, ki jo nosi opravilo; `TaskHdr` je 56-bajtna fiksna glava opravila; `current_owner_id` vrne identifikator lastnika trenutne niti.

Naloga, ki čaka `JoinHandle<T>`, se ob obveščanju o dokončanju uvrsti na koncu FIFO namesto v slot za zadnje prebujenje: sestavne naloge, pravočasi dokončane, običajno končajo v istem krogu; izvedba združevalke prve bi jo samo znova zablokirala. `JoinHandle<T>` izpolni `Future<Output = ExecResult<T>>`; pod `std` je ta vzdevek `io::Result<T>`, na goli plošci pa `hio_trait::IoResult<T>` brez dodeljevanja; ponuja `is_finished`, `cancel`, `detach` in `abort`. `JoinResultExt` na rezultatu ponuja `exec_error`, `is_cancelled`, `is_panicked` in `unwrap_or_cancel`, s čimer omogoča ločeno obravnavo preklica in panike.

### Časovno merjenje

`TimerWheel` je štirinivojsko časovno kolo z bitovskim matrikom; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` in `next_deadline_ns` zajemajo priklop, preklic, napredovanje in poizvedbe; `SLOT_CNT` in `WHEEL_SPAN` sta notranji konstanti zasnove knjižnice, `NS_PER_TICK` je javno dostopna privzeta časovna oznaka, `NS_PER_TICK_NZ` pa njena oblika `NonZeroU64`, ki jo uporabljajo konstruktorji časovnih oznak; `tick_ns` in `span_ns` poročata o trenutni časovni oznaki delovanja oziroma o najdaljši predstaviteljni dolžini. `WHEEL_SPAN` se vedno šteje v časovnih oznakah (2²⁴ pikslov), zato velja `span_ns = WHEEL_SPAN × tick_ns`: privzeto 1 ms pomeni približno 4,7 ure, 250 µs približno 70 minut, 125 µs pa približno 35 minut.

`sleep` in `sleep_until` vrneta `Sleep` z vgrajenim `TimerNode`, brez alokacije pomnilnika; vozlišče se inicializira na mestu že ob prvi anketi, zato notranji future, ki je že pripravljen, in `Timeout`, ki se nikoli ne anketira, zapišeta le opis roka, ne pa ustvarita vozlišča; `node` pred prvo anketo vrne `None`. `timeout` in `timeout_at` vrneta `Timeout<F>`; prekoračitev poroča kot `Elapsed`; `interval` vrne `Interval`, `tick` napreduje po obdobju in preskoči nabrane utripe. `Deadline` sprejme `Instant` (le `std`) ali vrednost v nanosekundah. `TimerSlot` je ponovno uporabljiv časovniški rež, ki ga je mogoče na mestu večkrat `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` in `poll_elapsed`; ponovna nastavitev na isti rok je prazna operacija.

`now_ns`, `now_ms`, `try_now_ns` in `try_now_ms` berejo monotono uro trenutno vstopnega konteksta; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` in `try_set_wall_clock_us` (samo `std`) berejo in zapišejo leno kalibrirano Unixovo stensko uro.

`register_reclaim`, `try_register_reclaim` in `unregister_reclaim` upravljajo 1 Hz kavelj za prevzem v vstopnem kontekstu, s periodom `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` poroča o številu sproženih vozlišč in izvedenih kavljev v enem napredku. `ReclaimId` zabeleži lastniški kontekst in ključ reže z generacijo ter je `!Send`; `ReclaimSlot` v gostiteljski strukturi z RAII upravlja idempotentno registracijo in odjavitev ob razgradnji. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` in `WakeHookId` upravljajo nizkoproračunske povratne klice, ki se izvedejo takoj po vrnitvi iz jedrske blokade.

`WeakReclaim<T>` zniža `Rc<T>` na šibko referenco in jo registrira, ritem ponovnega pridobivanja ne podaljša življenjske dobe lastnika: vsak utrip poskusi posodobitev le enkrat, ko je lastnik sproščen, postane ničelna operacija, `is_alive` in `has_reclaim` povrneta `false`, prosti cikel se na podlagi tega neomejeno ustavi. `new` zavije lastnika, `is_alive` neposredno preveri življenjski status.

Ko ura doseže `u64::MAX`, naslednji tiki ne obstaja: poizvedba za rok prevzema vrne `None`, sprožitev se obravnava kot brez roka, zanka ne kroži neskončno z

### Bazen za blokiranje

Blokirajoči povrtinec v celoti leži pod lastnostjo `std`. `BlockingPool` prvi delavski nit ustvari šele ob prvem `spawn`; niti, ki prazno čakajo dlje od `idle_timeout`, same od sebe odstopijo.

- `new(cfg)` in `with_wake(cfg, wake)`: ustvarita bazen po konfiguraciji, slednja prinaša vir zbuditve cikla.
- `spawn`: odda zaprto funkcijo in vrne `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: opazuje števec ali zapre bazen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: privzeta zgornja meja `DEFAULT_MAX_THREAD`, privzeti čas neaktivnosti `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` je kavelj, ki se za vsako delovno nit izvede enkrat pred prvo nalogo; privzeto ne izvaja nobene operacije, platforma pa ga lahko uporabi za nastavitev vezave na jedra za energijsko učinkovitost ali QoS v ozadju.
- `BlockingHandle` ureali `Future<Output = io::Result<R>>`, ponuja `is_finished`, `cancel` in `abort`; odvržen ročaj prekliče nalog.
- `spawn_blocking`, `try_spawn_blocking` in `worker_stack_byte`: oddajo zaporo v trenutno vstopni kontekst ali izračunajo spodnjo mejo sklada delovne niti (vsaj 8 MiB, odzivna na `RUST_MIN_STACK`).

### Prekjedrsko budenje in napake

- `WakeDrainQueue` in `WakeReturn`: `WakeDrainQueue` je prejemni nabiralnik žetonov na strani lastniške niti, `set_remote_wake` pa namesti vir cikličnega prebujanja; `WakeReturn` je ročaj proizvajalca, ki se preda oddaljeni niti. Žetoni med jedri neposredno pristanejo na kazalniku prejemnega nabiralnika zapisa naloge, ne da bi šli skozi kateri koli registr ali zahtevali zaklepanje; prejemni nabiralnik se ponovno uporablja po ciklih, žetoni z napačnim ciklom pa se nespremenjeni vrnejo pošiljatelju; ob uničenju konteksta se vrnejo v procesni sklad za ponovno uporabo.
- `CoreState` in `TaskWakeRef`: `CoreState` zajema preklopna vrata za spanje med nitmi in izpostavlja štiri konstante stanj: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` in `CORE_PENDING`; `TaskWakeRef` je 8-bajtni ročaj za neposredno prebujanje brez atomskih operacij, na lastniški niti pa se ustvari, prebudi in sprosti brez atomskih operacij.
- `UiWakeBridge`: okoli platformnega `UiWakeAdapter` združuje signale za prebujanje med nitmi in zagotavlja `new`, `adapter`, `is_armed` in `rearm_latch`.
- `BareCoreTlsSlot` in `register_bare_tls_hook`: na voljo sta le, če `not(feature = "std")`, in se uporabljata za objavljanje statičnih režnjev na jedro ter povratnih klicev na platformah brez operacijskega sistema.
- `ExecError`：razlikuje med preklicom naloge, paniko naloge, manjkajočim izvajalcem in zaprtim izvajalcem; v okolju `std` se pretvori v `std::io::Error`, v okolju brez operacijskega sistema pa v `hio_trait::IoError`, pri čemer je konkretni vzrok kodiran v polju izvornega sistemskega kode, zato lahko `JoinResultExt` še vedno razlikuje med preklicem in paniko. `TaskWakeRef` ohranja 8-bajtno atomskega ročaja, `TaskHdr` pa 56 bajtov; oba sta s kompilacijskim `assert_size!` fiksirana na določeni velikosti.

## Podrobnosti o oceni zmogljivosti

${ ./bench/detail.md }
