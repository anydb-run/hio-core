# hio_exec

Bërthela ndarjeje monobërtheshme e hio. Një fije sistemi operativ zotëron ekskluzivisht një bërthelë ekzekutive; detyrat, radhat e gatshme, rrotat e kohës dhe puseti e blloqimit i mban të gjitha kjo fije, rruga e nxehtë e ndarjes nuk përdor pengime dhe nuk emeton udhëzime atomike.

Ajo ofron lartë tre gjëra: krijim dhe zgjim detyrash, zgjim detyrash sipas afatit të fundit, dhe dorëzim thirrjesh bllokuese tek genët jashtë bërthelës. Ngjarjet e përfundimit hyjnë përmes drejtuesit të thirrësit, prandaj e njëjta bërthelë mund të punojë mbi një drejtues të vërtetë platforme ose mbi një backend testi deterministik me vetëm kujtesë.

## Vlerësimi i performancës

${ ./bench.md }

## Karakteristika kryesore

- Numërim i referencave anas: koka 56-bajtëshe e detyrës përdor numërim të thjeshtë tek gjeni mësues, vetëm zgjuaritët e klonuar ndërmjet bërthelave shkojnë në numërim të larguar; zgjimi lokal, klonimi dhe çlibërimi janë lexime-shkrime të thjeshta.
- Slotet e detyrave të paguara: pesë klasa madhësh nga 128 deri 2048 bajta, të aligjuruara në 16 bajta, priten nga faqet e 16 KiB; çdo bërthelë keshon blloqe të lira, rrugët e nxehta të nxjerrjes dhe përfundimit nuk emetojnë udhëzime atomike, adresa mbetet e pandryshuar gjatë kohëzgjatjes së detyrës; kur të gjithë blloqet e një faqeje kthehen, faqja dorëzohet direkt te allocatori global; klasat e madhësisë të papërdoruara për një cik 1 Hz rresht poashtu kthejnë blloqet e keshit te faqja, bërthelat e lira kështu nuk gruan memorie për kohë të gjatë. Futurat me kërkesa aligjirimi mbi 16 bajta kthehen te alokimi i pavarur i stivit.
- Ngjallje zero-atomike e rrënjës: ngjallësi i futurave rrënjë të `block_on` vendos numëruesin e referencave dhe bitin e ngjalljes në qelizat e thjeshta të filës zotërore; ngjallja lokale, klonimi dhe lëshimi nuk emetojnë udhëzime atomike; vetëm ngjallësitë e klonuara në fije të tjera ngrihen në referenca të forta dhe njoftojnë ciklin përmes fushave atomike. Ngjallja mbi-bërthelash dërgohet përmes një harku pa pengim, nuk merr më pengim për çdo ngjallje; në sinjalin e mbylljes, parë pritet që sinjalet mbi-bërthelash në tranzit të dalin, pastaj referencat lokale ende ekzistuese konvertohen në numërim referencash të forta, ngjallësitë vonesore mblidhen nga fija e fundit që i lëshon.
- Cikël me hyrje të vetme: ekzekutori bën vetëm një hyrje në kontekst për çdo rrugë; biletat e ngjalljes, avancimi i kohës dhe koordinatori i detyrave ripërdorin të njëjtën gjendje hyrjeje; një rrugë pa timerë merr pa kujdes mostrë të orarit të ripërdorur në cik 64 rrugësh; ciklet e lira ose pastër lokale nuk thirrën më orarin çdo rrugë.
- Rrotullim adaptiv i ngritur nga ngjalljet e largëta: vetëm kur biletat rrymojnë vërtet mbi-bërthelash, ose kur futa rrënjë vëren ngjallje të largët, buxheti i qëndrimit rifreskohet në `SHORT_SPIN_CNT`; çdo rrotullim që nuk gjen punë gjysmon. Cikli I/O pastër monobërthesh kështu ka zero rrotullime para pritjes në bërthelë, dhe mund të kapë ngjalljen tjetër sapo ndodh një valë e producentit të largët.
- Detyrat nuk mban referenca: detyrat e nxjerra përmes kontekstit të bërthelës regjistrojnë vetëm numrin e kontekstit, treguesin e kutisë së marrjeve dhe gjeneratën; krijimi dhe lëshimi çdo i kursen një numërim referencash; biletat mbi-bërthelash bien direkt në atë kuti marrjeje, nuk skanohet më regjistri global. Kutitë e marrjeve ripërdoren sipas gjeneratës, biletat e skaduara kthehen te dërguesi, prandaj ngjallësitë vonesore nuk shkruajnë në kontekstin e ri.
- Fshedhe gatishmërie pa alokim: unazë fikse 2 KB rezidente në keshin L1, shtesë një vend i zgjimit të fundit dhe një varg liste derdhjese hyrëse që përdor fushat e kokës së detyrës; pas kalimit të kulmit, fshedha kthehet në zënie fikse.
- Timer me kohë konstante: rrota kohore me katër nivele dhe 64 vende zë gjithsej 4 KB; afati i ardhshëm përcaktohet një herë përmes rrotullimit të bitmap-it dhe numërimit të zerove në fund, ndërsa të gjitha vendet bosh anashkalohen; ofrohet gjithashtu një `TimerSlot` i pavarur, që mund të rimbarkohet dhe të anulohet në vend. `with_tick_ns` mund ta ndryshojë shkallën në 250 µs ose 500 µs; struktura me katër nivele e 64 vendeve dhe zëri prej 4 KB mbeten të pandryshuara, ndërsa koha maksimale e shprehur gjatë një cikli të plotë shkurtohet sipas shkallës. Afatet nënshkallë përdorin rrugën e shpejtë me nanosekonda të sakta; përpara skadimit, listëlidhja mbetet e pandryshuar, ndërsa gjatë kalimit ndërmjet niveleve, e gjithë lista e skaduar shpërndahet në masë, duke ruajtur rendin FIFO brenda të njëjtit vend. Anulimi në masë bën vetëm një rillogaritje pasi hiqet vlera minimale aktuale, duke shmangur skanimin e përsëritur të secilit element.
- Orë e murit inertiale dhe kanga pas zgjimit: `now_ns` / `now_ms` lexojnë orën monotone të mbajtur në keshë nga ekzekutuesi i çdo cikli; `wall_clock_us` / `wall_clock_ms` përdorin kalibrim inertial për të shmangur thirrjet e shpeshta të sistemit `clock_gettime`; `register_wake_hook` u mundëson grupeve të lidhjeve ose makinave gjendjeje të regjistrojnë, sipas brezit, funksione kthimi me barrë të ulët pas kthimit nga zgjimi i bërthamës.
- Planifikim i grupuar me peshë: grupet ndihmëse të planifikimit zgjedhin sipas kohës virtuale minimale të ekzekutimit të shkallëzuar; shndërrimi i kuotave përdor tani përmbysjet me pikë fikse të parallogaritura, duke mjaftuar një shumëzim-me-shtim dhe një zhvendosje djathtas për llogaritjen e barrës, pa përdorur më pjesëtim me numra të plotë; çdo sondazh llogaritet sipas diferencës së orës së murit, ndërsa llogaritja e vetme kufizohet nga copëzimi bashkëpunues; koha kur një fije i merret procesorit nga sistemi operativ nuk regjistrohet te grupi i ndërprerë; edhe bllokimi i vërtetë brenda `poll` regjistrohet vetëm si një copëzë, pasi zotëron të gjithë procesorin dhe detyrat e bllokuara duhen t'u besohen grupit të bllokimit; bërthamat që nuk përdorin kurrë grupe ndihmëse i anashkalojnë plotësisht rivendosjet gjatë pushimit.
- Rikthim i memorisë së lirë: një hark rikthimi 1 Hz përparohet me cikin; tabelat e vendeve, puseti i buferit ose koordinatorët mund të kthejnë memorien fizike të lirë përmes tij, pa nevojë për një detyrë timeri të veçantë; harkat ruhen në një tabelë të dendur me tregues gjenerate, dhjetja dhe kontrolli i gjallërisë janë të dy me kohë konstante, pamja e ciklit ripërdorë të njëjtin bufer, gjatë funksionit të qëndrueshëm nuk bëhen më alokime; klasat e madhësisë të lira të tabelës së vendeve të detyrave ashtu varen në këtë cik, dhe vetëm kur ekziston realisht blloqe keshu, koha e rikthimit tjetër përfshihet në kufirin e qëndrimit.
- Pus i blloqimit me fillim të vonuar: detyra e parë bllokuese krijon fijen e punuesit; pas skadimit të pritjes së lirë, fija del vetë; bërthelat që nuk përdorin aftësinë e blloqimit nuk lënë fije reziduale; rezultatet kthehen përmes një kanali me një vlerë pa pengim; ana pritëse skanon pa marrë pengim; anulimi dhe mbyllja e pusit kthehen të dy në gabime të përcaktuara.
- Mbyllje e renditur: ekzekutori mbyll fillimisht zgjimin e rrënjës, pastaj anulon detyrat aktive, zbraz rruen e kohës, bashkon genët e punës, dhe për fundi çlibëron drejtuesin; zgjimet e vonuara godasin vetëm sinjalin e mbyllur.
- `no_std` + `alloc` dy-shinje: vetia e paraciluar `std` ofron orarin e sistemit, pusin e fijeve bllokuese dhe konvertimin e gabimeve të bibliotekës standarde; me vetitë e paraciluara të fikura, bërthela ndarjeje, rrota e kohës dhe kutia e marrjeve të biletave kompilojnë plotësisht; gjendja lokale bartet tani nga një ndërfaqe e unifikuar vendesh; platformat e thjeshta mund të përdorin `register_bare_tls_hook` për të regjistruar thirrjen kthimore "numër bërthele aktuale + tregues vendi për bërthelë"; kur nuk është regjistruar, kthehet te vendi statik i brendshëm i bërthelës 0.

## Rregullimi i skedave

- `src/lib.rs`: përmbledhje në nivel pakete dhe eksportim i ndërfaqeve publike.
- `src/task/`: kokat e detyrave, numërimi i referencave me bias, makinat e gjendjeve dhe dorezat fillestare të detyrave.
- `src/slab.rs`: keshat e vendeve të detyrave sipas klasave të përmasave për çdo bërthamë, ndarja në blloqe prej 16 KiB dhe riciklimi në nivel faqeje.
- `src/tls.rs`: vendi i unifikuar për gjendjet lokale të bërthamës, të dhënat lokale të fijeve pritëse dhe kthimet e vendeve në modalitetin pa makinë virtuale.
- `src/cold_mutex.rs`: reciprokësi për rrugët e ftohta: `Mutex` i pritësit ose një kyç vetëpërtëritës me një bajt në modalitetin pa makinë virtuale.
- `src/portable.rs`: përballimi i panikut, ndërprerja për shkak të mbipopullimit të numërimit të referencave dhe tërheqja pas lëshimit të kontrollit.
- `src/waker.rs`: tabela e zgjimit me dy rrugë, zgjuesit e huazuar dhe kutitë e hyrjes së bileteve ndërbërthamore.
- `src/queue/`: unaza e gatshme, listat e mbipopullimit, buxheti bashkëpunues dhe konteksti i bërthamës.
- `src/timer/`: rrota kohore, primitet e gjumit dhe të skadimit, timerët periodikë dhe kangët e riciklimit.
- `src/blocking.rs`: grup fijesh bllokuese që krijohen sipas nevojës dhe dalin kur janë të pavendosura (vetëm me `std`).
- `src/exec/`: cikli i ekzekutuesit, ora e sistemit dhe rendi i mbylljes.
- `src/join.rs`: dorezat për bashkimin e detyrave dhe zgjerimi i rezultateve.
- `src/comb.rs`: `join`, `try_join`, `select` dhe `Either` pa alokim.
- `src/error.rs`: arsyet e dështimit të detyrave.
- `examples/exec_loop.rs`: demonstrim i plotë: krijimi i detyrave të nxjerra, lëshimi i kontrollit, timerët, bllokimi dhe pastrimi gjatë mbylljes.

## Përdorim dhe interfaqe

```rust
//! Për të udhëzuar një `Executor` mbi një pasqirë mock deterministike: nxjerrje detyrash,
//! lëshim me bashkëpunim, pritje sleep, interval dhe timeout, shkarkim i një
//! skedari bllokuar, montim harku rikthimi 1 Hz, dhe demonstrim i anulimit
//! të detyrave të sfondit kur ekzekutori shkatërrohet.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Numëron cikit e rikthimit të pranuar.
struct TickHook {
  /// Numri i cikeve të pranuar.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Vendos një shenjë kur futa që e mban është hedhur.
struct DropProbe {
  /// Shenja e përbashkët me filën kryesore.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Vlera e mbledhur për demonstrim.
struct Summary {
  /// Dala e detyrës së nxjerrur, e lexuar përmes `JoinResultExt`.
  joined: u32,
  /// Dala e detyrës së nxjerrur përmes hyrjes së lirë.
  nested: u32,
  /// Dala e skedari bllokuar të shkarkuar.
  offloaded: u32,
  /// Numri i cikeve të rikthimit të pranuar gjatë gjumit të futurës rrënjë.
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
    // Detyra e nxjerrur lëshon tre herë para se të prodhojë vlerën.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Hyrja e lirë tregon në kontekstin ku kjo fije hyri.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Skedari bllokuar ekzekutohet jashtë bërthelës dhe kthen rezultatin përmes ciklit.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Një cik për çdo periudhë, i ofruar nga e njëjta rrotë e kohës 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Gjumi i brendshëm tejkalon afatin, prandaj garat mbërrijnë para skadimit.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Detyra e anuluar raporton anulimin jo vlerën e kthimit.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Pas kalimit të një intervali nga orari i simuluar, harku 1 Hz aktivizohet.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Detyra e sfondit qëndron këtu; hedhja e ekzekutorit e anulon atë.
    // Sondi mbahet nga futa, prandaj detyrat e pa-skanuara e hedhin ende.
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

Demonstrim i plotë në `examples/exec_loop.rs`, i ekzekutuar mbi backend-in e testit deterministik.

## Interfaqe

### Ekzekutori

`Executor<D, C = SystemClock>` është alias i `ExecutorWithClock<D, C>` nën `std`, lidh një kontekst bërthele me një koordinator; platforma e thjeshtë nuk ka orar sistemi, prandaj `Executor<D, C>` duhet të japë tipin e orarit shprehësisht. Një strukturë e vetme gjenerece mbart të dyë ndërtimet, cikli dhe renditja e mbylljes shkruhen vetëm një herë.

- `new`, `with_driver_clock`, `with_clock`: ndërtim respektivisht me orarin e sistemit, orarin e vet të koordinatorit ose orar arbitrar; `new` disponohet vetëm nën `std`.
- `driver`, `ctx`, `local_wake`, `enter`: marrje e drejtuesit, kontekstit të bërthelës, dorëzuesit të zgjimit cikor, ose hyrje në kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: nxjerrje detyrash, dorëzim skedari bllokuar, vendosje konfigurimit para krijimit të pusit; dy të fundit ekzistojnë vetëm nën `std`.
- `set_poll_budget`, `poll_budget`: vendosje ose lexim i buxhetit të skanimit; `PollBudget` ndahet në buxhet detyrash me bashkëpunim dhe buxhet rrotullimi zënë në nivel përdoruesi, `from_mode` e mban `PollMode::BusyPoll` te një dritare rrotullimi që nuk tejkalon 50 µs, strategjitë e tjera pritim mbajnë buxhet ndërprerësi.
- `register_reclaim`, `unregister_reclaim`: shtim-heqje kokash rimëkimi 1 Hz.
- `block_on`: udhëzon futa rrënjë. Çdo rrugë parë zbën biletat mbi-bërthelash, përparon rrotën e kohës dhe cikin e rikthimit, ekzekuton një rrugë buxhet bashkëpunimi; rruga e shpejtë monobërthesh hyj direkt në rrugën tjetër kur radha lokale, biletat e pritshme ose ngjallja rrënjë kanë ende punë, vetëm kur të tre janë bosh pres. Pa timerë dhe kur koordinatori `has_dirty_reclaim()` është i rremë, kalohet `None` për bllokim të pafund, përndryshe pritje me kufi sipas afatit më të afërt. Përcaktimi i radhës lokale bosh lexon vetëm numëruesin e gjatësisë, nuk skanon unazën e gatshme. Një rrugë ku rrota e kohës nuk ka afate, nuk ka hark rikthimi dhe koordinatori nuk është i ndotur tejkalon leximin e orarit, leximi qetëson në pozicionin e avancimit të fundit; afatet relative të montuara më vonë dhe cikit periudhore parë i rifreskojnë leximin me orarin, pastaj i çojnë në kohë absolutë. Hyrja përsëri brenda një future që udhëzohet nga vetë ekzekutori raporton gabim direkt.
- Zbaton `Clock` dhe `LocalSpawn`; deshtrimi mbyll sinjalet në rend fiks, anulon detyrat, bashkon genët e punës dhe çlibëron drejtuesin.

`SystemClock` merr si origjinë `Instant`, leximet janë nanosekonda monotone, jashtë kohës së gjumit të sistemit, ofrohet vetëm nën `std`. Në platformën e thjeshtë, thirrësi përdor `with_clock` për të dhënë `Clock`-in e vet.

### Konteksti i bërthelës dhe detyrat

`CoreContext` mban fshedhën e gatishmërisë, tabelën e detyrave aktive, rruen e kohës, kutinë e kuponave ndërbërthelës dhe pusin e bllokuar.

- `new`, `with_now_ns`: krijim nga zero ose nga lexim i dhënë.
- `enter`: hyrje në kontekst derisa gjuarsi deshtrimohet; `spawn` derivon detyrë.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ekzekutim një raundi buxheti bashkëpunimi, deri te inaktiviteti, ose vetëm përpunim kuponash të larguara.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avancim dhe pyetje të vijës kohore; `next_deadline_ns` lexon keshin e rifreskuar çdo montim, çelie dhe avancim, pyetja vetë nuk merr rrotën e kohës.
- `next_slab_reclaim_ns`: ciku tjetër 1 Hz i rikthimit të lirë të slotesh detyrash, kthehet vetëm kur ekzistojnë blloqe keshu.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ekzistojnë vetëm me `std`.

Rradha e gatshme drejtohet nga `CoreContext::drive_budget` dhe `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` dhe `clear` janë hollësi të brendshme të organizimit të kretit. `drive_budget` kthen `DriveStat { polled, has_more }`. `COOP_BUDGET` është buxheti publik i bashkëpunimit; kapaciteti i unazës, kufiri i marrjeve radhazi me LIFO dhe format e fiksuara janë konstante të brendshme të kretit, të paemërtuara nga jashtë.

`spawn_local` dhe `try_spawn_local` nxjerrin detyra në kontekstin aktual të hyshur, `yield_now` lëshon një herë dhe ia lë risistemizimin anës FIFO. `RawTask` ofron ndarje në nivel detyre, anulim, ngjallje dhe bashkim; `TaskSched` është kontrata e ndarësit që detyra mban, `TaskHdr` është krye detyre fiks 56 bajta, `current_owner_id` kthen numrin e zotërores së filës aktuale.

Detyra e mbledhjes që pret `JoinHandle<T>` vendoset te ana FIFO nga njoftimi i përfundimit, jo te vendlotja e ngjalljes së fundit: detyrat e nivelit që sapo përfunduan zakonisht mbarojnë në të njëjtën rrugë, ekzekutimi i parë i mbledhësit e bën vetëm ta bllokojë sërë atë. `JoinHandle<T>` zbaton `Future<Output = ExecResult<T>>`; nën `std` ky alias është `io::Result<T>`, në platformën e thjeshtë është `hio_trait::IoResult<T>` i pavarur nga alokimi; ofron `is_finished`, `cancel`, `detach` dhe `abort`. `JoinResultExt` mbi rezultat ofron `exec_error`, `is_cancelled`, `is_panicked` dhe `unwrap_or_cancel`, që lejohen të trajtohen dallimisht anulimi dhe paniku.

### Kohëzgjatje

`TimerWheel` është një rrotë kohore me katër nivele dhe bitmap; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` dhe `next_deadline_ns` mbulojnë montimin, anulimin, përparimin dhe pyetjet; `SLOT_CNT` dhe `WHEEL_SPAN` janë konstante të brendshme të kretit, ndërsa `NS_PER_TICK` është shkalla parazgjedhëse publike, dhe `NS_PER_TICK_NZ` është forma e saj `NonZeroU64` për konstruktorët e shkallës; `tick_ns` dhe `span_ns` raportojnë shkallën aktuale të ekzekutimit dhe kohën më të gjatë që mund të shprehet. `WHEEL_SPAN` llogaritet gjithmonë në shkallë (2²⁴ faza), prandaj `span_ns = WHEEL_SPAN × tick_ns`: me vlerën parazgjedhëse prej 1 ms, kjo është rreth 4,7 orë; me 250 µs, rreth 70 minuta; me 125 µs, rreth 35 minuta.

`sleep` dhe `sleep_until` kthejnë `Sleep` me `TimerNode` të brendashkruar, pa alokim memorie; nyja nitializohet në vend gjatë skanimit të parë, prandaj `Timeout` ku futa e brendshme është e gatshme, nuk skanon kurrë, shkruan vetëm përshkrimin e afatit, nuk ndërtë nyje, `node` kthen `None` para skanimit të parë. `timeout` dhe `timeout_at` kthejnë `Timeout<F>`, skadimi raportohet `Elapsed`; `interval` kthen `Interval`, `tick` avancon sipas periudhës dhe tejkalon cikit e grumbuluara. `Deadline` pranon `Instant` (vetëm `std`) ose lexim në nanosekonda.

`register_reclaim`, `try_register_reclaim` dhe `unregister_reclaim` menaxhojnë kangët e riciklimit 1 Hz që hyjnë në kontekst, me periodë `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raporton numrin e nyjeve të aktivizuara dhe të kangëve të ekzekutuara gjatë një përparimi. Regjistrimi bëhet në kontekstin ku hyhet gjatë thirrjes ose në kontekstin e emërtuar nga `Executor`/`CoreContext`; `ReclaimId` i kthyer regjistron kontekstin pronar dhe çelësin e vendit me brezin e tij, dhe është `!Send`: anulimi kontrollon vetëm kontekstin pronar, pavarësisht se cili kontekst është aktiv aktualisht; pasi pronari shkatërrohet, kthehet `false`.

`WeakReclaim<T>` e ul `Rc<T>` në referencë të dobët pastaj regjistron; ritmi i rikuperimit nuk zgjat jetëgjatësinë e pronarit: çdo ritëm përprov të ngjitet një herë vetëm, kur pronari është liru bëhet operacion bosh, `is_alive` dhe `has_reclaim` kthejnë të dyja `false`, qarku i zbrazët parkohet pa përfundim sipas kësaj. `new` mbështjell pronarin, `is_alive` konteston drejtpërdrejt jetën.

### Pus i bllokuar

Pusi i blloqimit i tërë gjendet nën vetinë `std`. `BlockingPool` krijon fijen e parë punuese vetëm në `spawn` të parë, fijat që qetësohen mbi `idle_timeout` dalin vetë.

- `new(cfg)`, `with_wake(cfg, wake)`: krijon pushtin sipas konfigurimit, e dyta sjell burim zgjimi qarkor.
- `spawn`: dorëzim i mbyllur dhe kthim `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: vëzhgim numrash ose mbyllje pusi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: kufiri paracilar `DEFAULT_MAX_THREAD`, pritja paraciluar `DEFAULT_IDLE_TIMEOUT`; `worker_init` është hark që çdo fije punuese e ekzekuton një herë para detyrës së parë, paracilar pa operacion, platforma mund ta përdorë për të vendosur lidhjen e bërthelës me efikasitet energjie ose QoS të sfondit.
- `BlockingHandle` zbaton `Future<Output = io::Result<R>>`, ofron `is_finished`, `cancel` dhe `abort`; hedhja e dorëzuesit anulon detyrën.
- `spawn_blocking` dhe `try_spawn_blocking`: dorëzim i mbyllur tek konteksti aktual i hyrjes.

### Zgjim ndërbërthelës dhe gabime

`WakeDrainQueue` është kutia e fletave nga ana e guhës së pronarit, `set_remote_wake` vendos burim zgjimi qarkor; `WakeReturn` është duapr prodhuesi i dhënë guhës së largët.

Biletat ndërbërthamore shkojnë drejtpërdrejt te treguesi i kutisë së hyrjes në regjistrimin e detyrës, pa kaluar përmes ndonjë regjistri dhe pa kyçje; kutia e hyrjes ripërdoret sipas brezit, ndërsa biletat me brez të papajtueshëm i kthehen siç janë dërguesit, kështu që zgjuesit e vonuar nuk shkruhen në kontekstin e ri; kur një kontekst shkatërrohet, kutia e hyrjes kthehet në rezervuarin e ripërdorimit të procesit, në vend që të anulohet.

`ExecError` dallon anulimin e detyrës, panikin e detyrës, mungesën e ekzekutorit dhe ekzekutorin e mbyllur; nën `std` kthehet te `std::io::Error`, në platformën e thjeshtë kthehet te `hio_trait::IoError`, me shkakun specifik të koduar në fushën e kodit origjinal sistemi, `JoinResultExt` prandaj vazhdon të ndajë anulimin nga paniku. `TaskWakeRef` mban të dëmtën 8 bajta zero-atomike, `TaskHdr` mban 56 bajta, të dyja ngjiten me `assert_size!` në kohë kompilimi.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
