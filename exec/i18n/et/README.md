# hio_exec

hio ühetuumaline skeeldumiskernel. Üks operatsioonisüsteemi lõim hõivab ühte teostuskärbi endale; ülesanded, valmijärjekord, ajaturas ja blokeerimispaak kuuluvad kõik selle lõimile. Skeeldumise soojal teel ei panda lukke ega saata atomseid käske.

Ülemistele kihtidele pakub kolme asja: ülesande loomine ja äratus, ülesande äratus tähtajaga ja blokeeritud kõude edastamine tuumavälisele lõigile. Lõpustused saadab kutsumise draiver, seega sama tuum töötab nii tõelise platvormi draiveriga kui ka puhtalt mälu põhise deterministliku testimise tagaküliga.

## Sooritusvõime hindamine

${ ./bench.md }

## Tuumajõud

- Ebasümmeetriline viidete lugur: 56-baайtes ülesandepäi kasutab omaniku lõik tavapärast lugurit; ainult tuumadevahelise klooniga ärataja käib kaugluguri kaudu, kohalik äratus, kloonimine ja vabastamine on tavalised lugemiskirjutamised.
- Lehtlukud ülesandekaustele: viis suuruseklassi 128 kuni 2048 baiti, lehtedest 16 KiB lehtedelt 16 baidi joondusega lõigatud; igas kärbes hoiab vaba blokki puhverit. Tuletamise ja lõpetamise soojal teel ei kasutata atomseid käske ning aadressi ei muudeta ülesande eluajal. Kui kõik blokid ühel lehel on tagastatud, antakse leht otse üle globaalsele jagajale; suuruseklass, mis ühe järjestikusese 1 Hz tsükli jooksul ei ole kasutusel, viiakse samuti puhverblokid lehele tagasi, nii et hinged kargad ei hoia mälku pikka aega. Future, mille joondusnõue ületab 16 baiti, langeb tagasi eraldiseisva kohverdimälule.
- Null-atomne juureäratamine: `block_on` juure future ärataja paigutab viitekalku ja äratamisbiti omaniklõimile kuuluvasse tavapärasesse ühtesse; lokaalne äratamine, kloonimine ja vabastamine ei kasuta atomseid käske; ainult teisele lõimile kloonitud ärataja tõstetakse tugevaks viiteks ja teavitatakse atomvälja kaudu ringi. Kärbesvaheline äratamine edastatakse lukuvaba hoki sloti kaudu, ei panna enam lukku iga äratamise korral; sulgemissignaalil oodatakse kõigepealt käimasolevate kärbesvaheliste signaalide väljumist, seejärel teisendatakse allesjäänud lokaalsed viited tugevateks viitekalkudeks; hilinenud äratajad vabastab see lõim, kes need viimaseks vabastab.
- Ühekordne sissepääsuring: teostaja teeb igas ringis ainult ühe kontekstisisene; äratamispileteid, aja edendust ja ülesandete juhtimist kasutatakse samal sisenejatel. Ümber, millel pole ajastit, võtab aeglukselt näidise taastamiskellalt 64-ringsel tsüklil; hinged või puhtalt lokaalne ring ei kutsu kella enam igas ringis.
- Kaugäratamisest ajastatud kohanduv keerutamine: seisatusbuudžeti taastatakse `SHORT_SPIN_CNT`-ile ainult siis, kui pilett tõepoolest naasis kärbes vahel, või kui juure future märgib kaugäratamist; iga keerutamine, millel tööd ei ole, poletatakse. Puhtalt ühetuumane I/O ring teeb seega tuuma ootamise eel null keerutust, samal ajal suudab kaugtootja purset järgmise äratamise kohe ära püüda.
- Ülesanded ei kanna viiteid: kärbe kontekstist tuletatud ülesand registreerib ainult kontekstnumbru, sissekastinäidiku ja generatsiooni; loomisel ja vabastamisel taandub viitekalku igal juhul ühe võrra. Kärbes vahel saadetud piletid langevad otse selle sissekasti, globaalset registreerimistabelit enam ei skaneerita. Sissekast taaskasutatakse generatsiooni järgi; aegunud piletid tagastatakse saatjale, nii et hilinenud ärataja ei kirjuta uude konteksti.
- Nullalocatsiooniga valmisolekujärjekord: 2 KB fikseeritud rõngas püsib esimese taseme mälus; lisaks on üks viimase äratuse kott ja intrusiivne ülevoolulaulkett, mis taaskasutab ülesandepäi väljasid. Tipulaadngu taandudes naaseb järjekord fikseeritud mahu juurde.
- Konstantse aja ajastamine: nelja tasemega 64-ahelaline bitikaardiga ajaratas hõivab kokku 4 KB. Järgmine tähtaeg leitakse korraga bitikaardi pöörlemise ja lõppsabitite loendamisega; kõik tühjad ahelad jäetakse vahele. Lisaks pakutakse sõltumatut `TimerSlot`-i, mille saab kohapeal ümber seada või tühistada. `with_tick_ns` võimaldab muuta ajastusmärke 250 µs või 500 µs suuruseks; nelja taseme 64-ahelaline paigutus ja 4 KB hõivatud maht jäävad samaks, kuid kogu ringi esindatav kestus lüheneb ajastusmärgi lühenemisel. Alamastmelised tähtajad kasutavad täpset nanosekundite kiirteed; enne tähtaja saabumist ei puuduta loendit, tasemeteülemisel ahelal jaotatakse kogu tähtajale jõudnud loend massiliselt uuesti ja sama ahela sees säilitatakse FIFO. Massiline tühistamine teeb pärast jooksva miinimumi eemaldamist ainult ühe ümearvutuse, vältides üksikaust uuesti läbivaatamist.
- Laisk seinakell ja ärkamisejärgsed konksud: `now_ns` / `now_ms` loevad iga ringi täituri vahemällu salvestatud monotoonse kella; `wall_clock_us` / `wall_clock_ms` kasutavad laiska kalibreerimist, et vältida sagedasi `clock_gettime` süsteemikõnesid; `register_wake_hook` võimaldab ühendusgruppidel või olekumasinatel registreerida põlvkondade kaupa madala koormusega tagasisidestusi, mis käivituvad tuuma ärkamisest naastes.
- Kaalutud rühmade ajastamine: abistav ajastimisrühm valib parima minimaalse skaleeritud virtuaalse tööaja põhjal; osakaalu teisendamiseks kasutatakse eelarvutatud fikseeritud-koma tagurpidi väärtusi – ühe korrutis-lisamise ja ühe paremale nihutusega saab arvestada, ilma täisarvulist jagamist tegemata. Iga päringu ajal arvestatakse seinakella erinevuse põhjal; ühe arvestuse ülempiiriks on koostööpõhine viil, ning operatsioonisüsteemi poolt kärbitud tuumaahela aega ei arvestata kärbitud rühma arvesse. Ka päringu sisene tõeline blokeerimine arvestatakse ainult ühe viiluna, sest see hõivab juba kogu tuuma ja blokeeritud ülesanded peaksid kuuluma blokeerimisrühmale. Tuumad, mis abistavaid rühmi kunagi ei kasuta, jätavad täielikult vahele tühjuse taastamise.
- Hinde mälutaastamine: 1 Hz taastamishook edeneb ringi järgi; slotitabelid, puhverpaad ja draiverid saavad sellega tagasi anda vaba füüsilise mäluta vajadusega eraldiseisva perioodilise ülesandeta; hook asub generatsioonimärgistusega tihedas slotitabelis – deregistreerimine ja elususe kontroll on konstantselt aja; tsüklipilt taaskasutab sama puhturit, stabiilses töös ei toimu enam jagamist. Ülesandekaste tühja suuruseklassid on samuti sidestatud selle tsükliga, ja järgmise taastamise aeg arvesse seisatuse piiri ainult siis, kui puhverblokke tõesti on.
- Laisk käituv blokeerimispaak: esimese blokeeriva ülesande käivitatud tööts lõim loodakse alles siis; pärast hinde timeouti lõim ise lõpetab; kärbes, mis blokeerimisevõimet ei kasuta, ei jätta jääk lõime. Tulemus tagastatakse lukkuvaba üheväärtusliku kanali kaudu; ootaja pollevib luketa; tühistus ja paagi sulgemine mõlemad teisendatakse selgeks veaks.
- Järjestatud sulgemine: teostaja sulgeb algusärataja, seejärel tühistab aktiivsed ülesanded, tühjendab ajakeresi, koondab töötraadi ja alles siis vabastab draiveri; hilinenud äratus tabab ainult juba suletud signaali.
- `no_std` + `alloc` kaks reelingu: vaikimisi `std` omadus pakub süsteemikella, blokeerimispaak ja standardkirjestuse veateisendust; vaikimisi omaduse sulgemisel koostatakse skeeldumistuum, ajaturad ja piletis sissekast täielikult, lokaalne olek kantakse edaspidi ühe unified slotiliidese kaudu; palja masina platvormil saab `register_bare_tls_hook` registreerida „praeguse kärbenumber + kärbes sloti näidik" tagasisidefunktsiooni; registreerimata jäädes langeb kärbes 0 sisseehitatud staatilisse sloti.

## Failide paigutus

- `src/lib.rs`: paketi ülevaade ja avalike liideste eksport.
- `src/task/`: ülesannete pealkirjad, nihkega viitearvestus, olekumasinad ja algupärased ülesandekäepidemed.
- `src/slab.rs`: iga tuuma suurusklassi ülesandeahelate vahemälu, 16 KiB leheküljeosad ja leheküljetasandilise taaskasutuse.
- `src/tls.rs`: tuumapõhise seisundi ühendatud ahel, võõrustajaprotsessi kohalikud andmed ja paljasmasina ahelate tagasisidestused.
- `src/cold_mutex.rs`: külma tee vastastikune välistamine: võõrustaja `Mutex` või paljasmasina ühebaidine spinnilukk.
- `src/portable.rs`: paanika summutamine, viitearvestuse ülevoolu lõpetamine ja loovutuse tagasivõtt.
- `src/waker.rs`: kahe tee ärkamistabel, laenatud ärkajad ja tuumadevahelised piletite postkastid.
- `src/queue/`: valmisolekurõngas, ülevooluloend, koostööeelarve ja tuuma kontekst.
- `src/sched/`: ajatükkidele tuginev koostööpõhine ennetav vahetus ja kaalutluslik õiglase järjekorra korraldus (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: ajaratas, magamise ja ajapiirangute primitiivid, perioodilised ajastused, kohapeal taaskäivitatav `TimerSlot`, 1 Hz taaskasutushook (`ReclaimSlot`) ning ärkamisejärgne hook.
- `src/blocking.rs`: vajaduse järgi loodav ja tühjuse korral lõpetav blokeeritud ahelapool (ainult `std` all).
- `src/blocking_job.rs`: blokeerivate ülesannete tüüpivarjamise üksus, tulemuseks mõeldud ühe väärtuse pesa ja `BlockingHandle` (ainult `std`).
- `src/stack.rs`: tööjoonte stacki alumise piiri arvutamine (`worker_stack_byte`, ainult `std`).
- `src/exec/`: täituri tsükkel, süsteemikell ja sulgemise järjekord.
- `src/step.rs`: võõrustaja sündmustsükli jaoks mõeldud mitteplokkiv üksisammuline juhtimisild (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: kolmeolekulise tuuma magamise servapõhine värav `CoreState` ning null-atomaarne otseühendus ärkamishalduri `TaskWakeRef`.
- `src/ui_wake.rs`: joontevaheline servade ühendamine võõrustaja kasutajaliidese ärkamisillaks `UiWakeBridge`.
- `src/join.rs`: ülesannete ühenduskäepidemed ja tulemuste laiendamine.
- `src/comb.rs`: nulli eraldamisega `join`, `try_join`, `select` ja `Either`.
- `src/error.rs`: ülesannete ebaõnnestumise põhjused.
- `examples/exec_loop.rs`: täielik näide: tuletatud ülesanded, loovutamine, ajastus, blokeerimine ja sulgemisel tehtav koristamine.

## Kasutamine ja liidesed

```rust
//! Deterministlikul mock taustal `Executor` käitamine: tuletada ülesandeid,
//! koostööüleandmine, oota sleepi, intervali ja timeouti, lahtiühenda üks
//! blokeeriv sulgu, paiguta 1 Hz taastamishook ja demonstreeri,
//! kuidas taustaülesanded teostaja hävitamisel tühistatakse.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Loeb saadud taastamistssüklite arvu.
struct TickHook {
  /// Saadud tsüklite arv.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Paneb lipu, kui selle hoidja future visatakse ära.
struct DropProbe {
  /// Lipp, mida jagatakse pealõimiga.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demoväärtus kogumiseks.
struct Summary {
  /// Tuletatud ülesande väljund, loetav `JoinResultExt` kaudu.
  joined: u32,
  /// Vaba sissepääsu kaudu tuletatud ülesande väljund.
  nested: u32,
  /// Lahtiühendatud blokeeriva sulgu väljund.
  offloaded: u32,
  /// Juure future unejooksu ajal saadud taastamistssüklite arv.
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
    // Tuletatud ülesand annab kolm korda üle enne väärtuse tootmist.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Vaba sissepääs viitab selle lõimi sisenevale kontekstile.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokeeriv sulgu töötab kärbes väljaspool ning tulemus saadetakse tagasi ringi kaudu.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Iga perioodi kohta üks tsükel, teenib sama 4 KB ajaturas.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sisemine sleep ületab tähtaega, seega konkurents aegub esimesena.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tühistatud ülesand teavitab tühistusest, mitte tagastab väärtust.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simuleeritud kell ületades ühe intervalli, 1 Hz hook käivitub.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Taustaülesand seisab siin; teostaja viskamine tühistab selle.
    // Proovik on future poolt kinni hoidud, seega mittepolitseeritud ülesand viskab selle siiski ära.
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

Täieliku demonstreerimise leiate `examples/exec_loop.rs`-st; see töötab deterministliku testimise tagaküliga.

## Liidesed

### Teostaja

`Executor<D, C = SystemClock>` seostub `std` all vaikimisi süsteemikellaga ning ühendab ühe tuuma konteksti ühe juhtimissüsteemiga; varustamata riistvara korral `not(feature = "std")` süsteemikella ei ole, mistõttu tuleb `Executor<D, C>` puhul kellatüüp selgesõnaliselt määrata. Üks ja sama generiivne rakendus toetab mõlemat koostamist ning tsükli ja sulgemise järjekord kirjutatakse ainult üks kord.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: konstrue
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: taaskes draiver, tuuma kontekst, tsüklilise äratamise käsivars, sisenemise kontekst või antud tuuma `CoreState`-i unerežiimi ääregeneraator.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: looge tööülesanne vaikimisi rühmas või määratud `SchedGroup`-is ning määrake või lugige sünkroniseerimisrühma osa.
- `spawn_blocking`, `set_blocking_cfg`: saatke blokeeriv sulund ning määrake selle konfiguratsioon enne puhvri loomist; mõlemad on olemas ainult `std` all.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: paigaldage või lugege küsitlemiselarvet; `PollBudget` jaguneb koostööülesannete eelarveks ja kasutajarežiimi hõivatud küsitlemise eelarveks. `from_mode` kaardistab `PollMode::BusyPoll`-i pöörlemisaknaks, mis ei ületa `MAX_BUSY_POLL_US`-i (50 µs), samal ajal kui ülejäänud ootestrateegiad säilitavad katkestuseelarve; `set_backoff_from_profile` kirjutab riistvara profiilist pärineva pöörlemise ja loovutamise sügavuse globaalsesse taganemiskonfiguratsiooni.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: lisage või eemaldage 1 Hz taaskasutuse konks või äratamiskutses, mis käivitub pärast blokeeritud ootuse lõppu.
- `set_ui_wake`, `clear_ui_wake`: paigaldage või eemaldage `UiWakeBridge`, et kaugelt äratamisel ühendada hosti UI sündmustsükkel ning taastada äärelahtrid automaatselt iga `poll_step`-i alguses.
- `block_on`: juhib juure future. Igal ringil kõigepealt tühjendatakse kärbesvahelised piletid, edendatakse ajaturas ja taastamistsüklit, teostatakse üks koostööbuudžeti ring; ühetuumase kiirteeel, kui lokaaljärjekord, ootavad piletid või juure äratamine on endiselt töös, siirdutakse otse järgmisele ringile – vaid kui kõik kolm on tühja, oodatakse. Kui ajastit ei ole ja draiveri `has_dirty_reclaim()` on vale, edastatakse `None` piiramatuks ootamiseks, muidu oodatakse piiranguga lähima tähtajani. Lokaalse tühja järjekorra kontroll lugeda ainult pikkusarvu, mitte skaneerida valmijärge. Ring, millel ajaturas pole tähtaega, pole taastamishooki ja draiveri on puhas, jätab kellalõike vahele; lugemine jääb eelmise edendamise kohale; seejärel paigutatud suhtelised tähtajad ja perioodilised tsüklid värskendavad esmalt kella kaudu seda lugemist, seejärel lahendavad absoluutseks ajaks. Oma draiveri future sees uuesti sisenemine tekitab otse vea.
- `poll_step`: viige kohalik eelarve ühe tsüklit mittblokeerivalt edasi; I/O kogumisel kasutatakse rangelt `Duration::ZERO`, ilma kutsejoont blokeerimata. Tagastatakse `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`, et hosti UI sündmustsükkel saaks järgmise sünkroniseerimise planeerida.
- Rakendab `Clock`i ja `LocalSpawn`i; lõpetamine sulgeb signaali, tühistab ülesanded, koondab töötraadi ja vabastab draiveri fikseeritud järjekorras.

`SystemClock` aluseks on `Instant`, lugemine on monotoonne nano, süsteemi magamiseaeg on välja jäetud, saadaval ainult `std` korral. Paljas masinal edastab kutsumistaja oma `Clock`-i `with_clock` kaudu.

### Tuumakontekst ja ülesanded

`CoreContext` hoiab valmisolekujärjekorda, aktiivsete ülesannete tabelit, ajakeresi, tuumadevaheliste märkide postkasti ja blokeerimispaaki.

- `new`, `with_now_ns`: loob nullist või antud lugemist kasutades.
- `enter`: sisenege konteksti kuni `CoreGuard`-i destruktorini; `spawn` ja `spawn_in` loovad tööülesandeid vaikimisi rühmas või määratud rühmas; `set_group_share` ja `group_share` loevad või kirjutavad rühma osa.
- `drive_budget`, `drive_until_idle`, `drain_remote`: täidab ühe koostöö eelarve vooru, töötab kuni vabaolekuni või käsitleb ainult kaugusmärke.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: viige ajatelge edasi ja päringige seda; `next_deadline_ns` lugeb iga kinnitamise, tühistamise ja edasiviimise käigus värskendatud vahemälu, ilma et päring ise ajaratast laenaks.
- `next_slab_reclaim_ns`: järgmine 1 Hz taaskasutuse impulss tööülesanderidade vabastamiseks; tagastatakse ainult siis, kui vahemälus on plokk. Kui lugemine on juba jõudnud `u64::MAX`-ini ja järgmine impulss põhjustaks ülevoolu, tagastatakse `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` on olemas ainult `std` all.

Valmisolekurivi juhib `CoreContext::drive_budget` ja `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ja `clear` on paketi sisekujunduse üksikasjad. `drive_budget` tagastab `DriveStat { polled, has_more }`. `COOP_BUDGET` on avalik koostööeelarve; rõnga mahtuvus, LIFO järjestikuse väljavõtmise ülempiir ja fikseeritud kuju on paketi sisekujunduse konstandid, mida väljaspool ei nimetata.

- vabad sisenemispunktid: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` suunavad tööülesandeid ja päringivad või kohandavad rühma kaalu praegusesse konteksti.
- Koostöölik üleminek ja eelõigus: `yield_now` tagastab `YieldNow`, loovutab korra oma korda ja annab ümberkorraldamise FIFO poolele; `maybe_yield` tagastab `MaybeYield` ja loovutab ainult ajatükki lõppedes; `need_preempt`, `preempt_slice_ns` ja `set_preempt_slice_ns` loevad ning konfigureerivad iga tuuma koostööajatükki (vaikearv on `DEFAULT_PREEMPT_SLICE_NS`).
- Kaalutud sündsundegrupp: `SchedGroup` (sisaldab `DEFAULT`, `from_raw`, `as_u8` ja `index`) tähistab grupidanumbrit, mille ülempiir on `MAX_SCHED_GROUP`, ning vaikekaal on `DEFAULT_SHARE`.
- Nulldiskompositsiooniga kombinaatorid: `join`, `try_join`, `select` ja `Either` teostavad kutsuja virna peal fikseeritud arvuga paralleelseid päringuid või võistlusi.
- Ülesandehoidik: `RawTask` pakub ülesandetasandi sündsundumist, tühistamist, äratamist ja ühendamist; `TaskSched` on ülesandega kaasas olev sündsundumisleping, `TaskHdr` on fikseeritud 56 baiti suurune ülesandevärv, `current_owner_id` tagastab praeguse lõimitöötluse omaniku ID.

`JoinHandle<T>` ootamine: ühendusülesand paigutatakse lõpetusteate kaudu FIFO otsale, mitte viimase äratamise slotile: just lõppenud sama taseme ülesanded tavaliselt lõpetavad samas ringis, ühendaja esmalt käivitamine ajaks seda uuesti ootma. `JoinHandle<T>` teostab `Future<Output = ExecResult<T>>`; `std` korral on see alias `io::Result<T>`, paljas masinal jagamist sõltumatu `hio_trait::IoResult<T>`; pakub `is_finished`, `cancel`, `detach` ja `abort`. `JoinResultExt` lisab tulemusele `exec_error`, `is_cancelled`, `is_panicked` ja `unwrap_or_cancel`, lubades tühistust ja panikut eristada.

### Ajastus

`TimerWheel` on nelja tasemega bitikaardiga ajaratas; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` ja `next_deadline_ns` hõlmavad kinnitamist, tühistamist, edasiviimist ja päringut; `SLOT_CNT` ja `WHEEL_SPAN` on paketi sisekujunduse konstandid, `NS_PER_TICK` on avalik vaikimisi ajastusmärk, `NS_PER_TICK_NZ` on selle `NonZeroU64` vorm, mida kasutavad ajastuskonstruktorid; `tick_ns` ja `span_ns` teatavad töö ajal kasutatavast ajastusmärgist ja esindatavast maksimaalsest kestusest. `WHEEL_SPAN` arvutatakse alati ajastusmärkide kaupa (2²⁴ tiket), mistõttu `span_ns = WHEEL_SPAN × tick_ns`: vaikimisi 1 ms korral on see ligikaudu 4,7 tundi, 250 µs korral ligikaudu 70 minutit ja 125 µs korral ligikaudu 35 minutit.

`sleep` ja `sleep_until` tagastavad sisemise `TimerNode`-ga `Sleep`-i, ilma mäludiskompositsioonita; sõlme alustatakse kohapeal juba esimesel päringul, mistõttu sisemine future on juba valmis; `Timeout`, mis ei päringu kunagi, kirjutab ainult tähtaja kirjelduse ega loo sõlme, `node` tagastab enne esimest päringut `None`. `timeout` ja `timeout_at` tagastavad `Timeout<F>`, mille ületäitumisel teatatakse `Elapsed`; `interval` tagastab `Interval`, `tick` liigub perioodiliselt edasi ja jätab maha jäänud taktid vahele. `Deadline` aktsepteerib `Instant`-i (ainult `std`) või nanosekundite arvu. `TimerSlot` on korduvkasutatav taimeripesa, mida saab kohapeal korduvalt `arm`, `arm_after`, `rearm`, `rearm_after` ja `disarm` ning mille kohta saab teha `poll_elapsed`; sama tähtajale ümberlaadimine on tühitoiming.

`now_ns`, `now_ms`, `try_now_ns` ja `try_now_ms` loevad konteksti sisenemise hetke monotoonse kella aega; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` ja `try_set_wall_clock_us` (ainult `std`) loevad ja kirjutavad loidalt kalibreeritud Unixi seinakella aega.

`register_reclaim`, `try_register_reclaim` ja `unregister_reclaim` haldavad konteksti sisenemisel registreeritavaid 1 Hz taaskasutushook'eid, mille periood on `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` teatab ühe edasiviimise käivitunud sõlmede ja täidetud hook'ide arvust. `ReclaimId` salvestab omanikukonteksti ja põlvkonnaga pesa võtme ning on `!Send`; `ReclaimSlot` haldab peremeesstruktuuris RAII abil idempotentset registreerimist ja lõpetamisel eemaldamist. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` ja `WakeHookId` haldavad madala koormusega tagasisidestusi, mis täidetakse kohe pärast tuuma blokeerimise lõppu.

`WeakReclaim<T>` langetab `Rc<T>` nõrgaks viiteks ja registreerib; tagasiandmise tsükkel ei pikenda omaniku eluiga: iga tsüklis üritatakse viidet tõsta vaid üks kord, omaniku vabastamisel toimib nulloperatsioonina, `is_alive` ja `has_reclaim` tagastavad mõlemad `false`, vaba tsükkel parkib seetõttu lõpmatult. `new` ümbritseb omaniku, `is_alive` kontrollib elujõulisust otse.

Pärast kella jõudmist väärtusele `u64::MAX` järgmist takti ei ole: taaskasutuse tähtaja päring tagastab `None`, käivitamist käsitletakse samuti tähtajatena, tsükkel ei pöördu tühja ületäitumise korral ringi ega täida hook'eid igal voorul uuesti.

### Blokeerimispaak

Blokeerimispaak asub tervikuna `std` omaduse all. `BlockingPool` loob esimese tööts lõimi alles esimesel `spawn`-il; `idle_timeout`-i ületanud hinged lõim ise lõpetab.

- `new(cfg)`, `with_wake(cfg, wake)`: loob konfiguratsiooniga pooli, teine lisab tsükli ärkumise allika.
- `spawn`: esitab sulgefunktsiooni ja tagastab `BlockingHandle<R>`i.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: vaatleb lugujaid või sulgeb paagi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: vaikepiirang on `DEFAULT_MAX_THREAD`, vaikeseisundiaeg `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` on hook, mida iga tööjooksuühik täidab enne esimest ülesannet, vaikimisi ei tehta midagi, platvorm võib seda kasutada energiatõhusate tuumade sidumiseks või taust-QoS-i seadmiseks.
- `BlockingHandle` rakendab `Future<Output = io::Result<R>>` ja pakub `is_finished`, `cancel` ning `abort`; käsi maha jätmine tühistab ülesande.
- `spawn_blocking`, `try_spawn_blocking` ja `worker_stack_byte`: esitavad praegusesse konteksti kinnistatud funktsiooni või arvutavad tööjooksuühiku virna põhja (vähemalt 8 MiB, vastavalt `RUST_MIN_STACK`ile).

### Tuumadevaheline äratus ja vead

- `WakeDrainQueue` ja `WakeReturn`: `WakeDrainQueue` on omanikjooksuühiku poolel asuv piletite postkast, `set_remote_wake` paigaldab tsüklilise äratamisallika; `WakeReturn` on kaugemale jooksuühikule antud tootjahoidik. Tuumadevahelised piletid jõuavad otse ülesande salvestatud postkastinäitajani, ilma igasuguse registrita ja lukustamata; postkastid taaskasutatakse põlvkondade kaupa, vale põlvkonnaga piletid tagastatakse otse saatjale ning konteksti hävitamisel naasevad need protsessisisese taaskasutuspuuri.
- `CoreState` ja `TaskWakeRef`: `CoreState` kapseldab jooksuühikutevahelise une serva juhtimist ning pakub nelja olekukonstanti: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ja `CORE_PENDING`; `TaskWakeRef` on 8 baiti suurne null-atomaarne otseühendusega äratamishoidik, mille loomine, äratamine ja vabastamine omanikjooksuühikus toimuvad null-atomaarselt.
- `UiWakeBridge`: ühendab platvormi `UiWakeAdapter` ümber jooksuühikutevahelised äratamissignaalid ning pakub funktsioone `new`, `adapter`, `is_armed` ja `rearm_latch`.
- `BareCoreTlsSlot` ja `register_bare_tls_hook`: saadaval ainult juhul, kui `not(feature = "std")`, ning kasutatakse paljasraudvara platvormidel iga tuuma staatilise pesa ja tagasisidestuse avaldamiseks.
- `ExecError`: eristada ülesande tühistamist, ülesande paanikat, täitja puudumist ja täitja sulgemist; `std` all teisendatakse see `std::io::Error`-iks, puhtal raudvarustusel aga `hio_trait::IoError`-iks, lisaks kodeeritakse konkreetne põhjus algse süsteemikoodi väljasse, mistõttu suudab `JoinResultExt` endiselt eristada tühistamist paanikast. `TaskWakeRef` säilitab 8 baiti null-atomilise käepideme, `TaskHdr` säilitab 56 baiti; mõlemad on fikseeritud kompilatsiooniaegse `assert_size!` abil.

## Sõbralik soorituse hindamise üksikasjad

${ ./bench/detail.md }
