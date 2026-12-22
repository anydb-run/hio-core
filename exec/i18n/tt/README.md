# hio_exec

hio ber yadrolı sälätätü yadrosı. Ber OS potog ber bäyetämä tämgenä tuqqan bätänä ala; täşlätlär, äzerlek çiratları, wäqit tupları häm blok pool'läre şul potoga tiешlär, sälätätüneñ çıl yuluğında töwlär qoyılmağay, atomik qomandalar da birlenmäs.

Ул югары катламга өч нәрсә бирә: бурыч ясап уяту, соңгы вакыт буенча бурыч уяту, туктау чакыруларын төптән тышкы потокларга тапшыру. Тамамланган вакыйгалар чакыручының драйверы аша китерелә, шуңа күрә бер үк ядро җанлы платформа драйверларында да, чиста хәтерле детерминизм тикшерү аңлатмасында да эшли ала.

## Перформанс бәяләү

${ ./bench.md }

## Төп үзенчәлекләр

- Бейсленгән шайлау санаучысы: 56 бай бурыч башы иялек иткән потоқта гади санак белән эшли, бары тик төп аша копияләнгән уятычы гына ерак санакка күчә; җирле уяту, копияләү һәм бүлү — барысы да гади укый-язу.
- Betlängän täşläk slottarı: 128 än 2048 baytqa qädär beş üläm klamı 16 bayt tigezlängän räweştä 16 KiB betlärdän kiselä, här bäyetämä buş blok'larıñ kägeylän, torşerü häm tämamlaşu çıl yulları atomik qomandalar birlämi, adres täşläk yashäw wäqıtında üzgärme; betteñ barlıq blok'ları qire qaytqaç, bet töpän globaläye bölep-aluçığı taqşırıla, ber aralıq 1 Hz taktsı buş bulğan üläm klamı da käge blok'larıñ betkä qire çığara, buş bäyetämälär şuna ozyñ wäqıt häterä totıp qalmaq. 16 baytqan artıq tigezläw täläp itkän future ayırım heap bölep-alugan qire qayta.
- Nöl atomik tamır uñatış: `block_on` tamır future uñatıçı referensia sanın häm uñatış bilgeseneñ iya bulğan potogıñ gadi urınına quya, şırlı uñatış, klonalma häm qire qaytaru atomik qomandalar birlämi; başqa potolargan klonalanğan uñatıçlar qına köçle referensiağa kütlärälä häm atomik feld aña xəbär itä. Bäyetämälär aña uñatış ber töwsöz hook urını aña birlä, här uñatıştan soñ töw qoyılmağay; yağılış sinyalında berençe çiratta eşläwçe bäyetämälär aña signallär tämamlanşın kötelä, anğa soñra qalğan şırlı referensialar köçle referensia sanına aylana, soña qalğan uñatıçlar soñğı añarnı qire qaytarğan pot täräfıñän çığara.
- Ber tapqır kerü sıqlı: İğläç iäyän här tüñgeretä ber genä kontekst kerış yasağay, uñatış biletläre, wäqit algä baru häm täşläk häräqäte ber ük kerış xälätep kuşlanä; taimer bulmagan tüñgerik 64 tüñgerik taktsı belän wağıştıryp sään uñatışında sañ wäqıt oquş yasagay, buş yäki şırlı sıqıllar här tüñgeretä wäqıt oquş yasağaymı.
- Eraq uñatış җitäklängän adaptiv spin: Bilet bäyetämälär aña qire qaytğanda qına, yäki tamır future eraq uñatışnı kürgändä qına, spin büdçeti `SHORT_SPIN_CNT` qına qire kayar; här spin eş tapmağanda yarıkka bölänä. Sañ ber bäyetämälä I/O sıqlı şuna bäyetämädä kötüñ başlap nöl spin, eraq çiteşterüçe şartlaularınan soñ igençe uñatışnı tiç totaqara.
- Täşlätlär referensia totmağay: Bäyetäm kontekstı aña torşerelgän täşlätlär kontekst nomerin, qırçıu poçtası kürsätkäçe häm çil qına yazdırğa, torşerü häm qire qaytaru härberse ber referensia sanınan kimerä; bäyetämälär aña biletlär şul qırçıu poçtasına turı töşä, globalä registrnı tikşerü tämamana. Qırçıu poçtaları çilän rekuðanala, qısa biletlär çibärüçegä qire qayta, şuna soña qalğan uñatıçlar añğä kontekstlarga yazma qaldırmağay.
- Бүлмәсәк әзерлек тизмә: 2 KB тикәрлек әйләнә беренче дәрәҗә кэштә тотылып тора, шулай ук соңгы уятылган урын һәм бурыч башы кырларын кабат кулланучы артыкка чыгу зинҗиры бар; чык киткәннән соң тизмә баштагы тикәрлек зурлыгына кайта.
- Тотрык вакытлы таймер: дүрт дәрәҗәле, 64 урынлы бит карталы вакыт тәгәрмәче гомумән 4 KB урын ала; киләсе тәмамлану вакыты бит картасын борып һәм ахыргы нульләрне санап бер тапкыр гына исәпләнә, буш урыннар тулысынча үткәрелә; шулай ук урынында яңадан урнаштырып һәм юкка чыгара алу мөмкин булган аерым `TimerSlot` тәкъдим ителә. `with_tick_ns` масштабны 250 µs яки 500 µs итеп үзгәртә ала; дүрт дәрәҗәле 64 урынлы урнаштыру һәм 4 KB куллану үзгәрми, ә тулы әйләнештә күрсәтелә алган вакыт масштаб кыскаруы белән кыскара; субмасштаблы тәмамлану вакытлары төгәл наносекунд юлы белән эшләнә, вакыты җитмәгәнче исемлек үзгәрми, дәрәҗәләр арасындагы бәйләнеш булганда тәмамланган исемлекнең бөтен өлеше берьюлы яңадан бүленә, бер үк урын эчендә FIFO саклана. Күпләп юкка чыгару хәзерге минималь кыйммәтне алып ташлаганнан соң бер генә тапкыр яңадан исәпли, шуңа күрә һәрберсен аерым сканерлау кирәкми.
- Инерт стенд-сәгать һәм уяну элмәкләре: `now_ns` / `now_ms` һәр әйләнештә башкаручы кэшта тоткан монотон сәгатьне укый; `wall_clock_us` / `wall_clock_ms` юк санын азайту өчен инерт калибрлау куллана, еш `clock_gettime` системалы чакыруларыннан саклана; `register_wake_hook` тоташтыру пулына яки халәтләр машинасына һәр чор буенча ядро уянганнан соңгы аз чыгымлы кире чакыруны теркәргә мөмкинлек бирә.
- Үлчәмле төркемнәрне планлаштыру: ярдәмче планлаштыру төркеме минималь масштабланган виртуаль эш вакыты буенча иң яхшысын сайлый; өлешне алмаштыру алдан исәпләнгән нокталы кире кыйммәткә күчерелә — исәпкә алу өчен бер тапкыр тапкырлап-кушу һәм бер тапкыр уңга күчерү генә җитә, бөтен саннарга бүлү кирәкми; һәр сорашуда стенд-сәгать аермасы буенча исәпләнә, бер тапкыр исәпләүнең өске чиге — хезмәттәшлекле вакыт кисәге; процессор потогы операция системасы тарафыннан алган вакыт алган төркемгә язылмый; poll эчендәге чын блоклану да бер кисәк генә санала, чөнки ул бөтен процессорны үзенә алып тора, ә блокланган биремнәр блоклану пулына тапшырылырга тиеш; ярдәмче төркемне беркайчан да кулланмаган процессорлар буш торгандагы яңартуны тулысынча үткәрми.
- Buş häter çağarış: 1 Hz çağarış hook sıqlı belän algä bara, slot tablitsaları, bufer pool'ları yäki driver'lar buş fizik häterni qire qaytarırğa mömkin, ayırım taimer täşläge kerekme; hook'lar çilley tikşerelgän tuğız slot tabitsasında saqlana, terkäleşe beteru häm yaşıw tikşerüce totorak wäqıtta, takt fotoşotnarı ber ük bufernı kuşlanälär, totorak eştdä bölep-alu yuq; täşläk slot tabitsasınıñ buş üläm klamnarı da şul taktqa tolaşğaç, häm bar käge blok'ları bulğanda qına kiläse çağarış wäqıtı spin çigenä kerelä.
- Wağıştırp blok pool: Berençe blok täşläk eşçe potın törä, buş wäqıt çigenän soñ pot üse çığa, blok mömkinlekleren kuşlanmağän bäyetämälärdä pot qalmaq; näticälär töwsöz ber qiymät kanal aña qire qaytıla, kötüçän eşçä töwsöz räweştä tikşerä, qımçartu häm pool yağılış açaq xata bulärak aylana.
- Тәртипле ябу: башкаручы башта тамыр уятуны япа, аннары актив бурычларны кире ала, вакыт тәгәрмәчнәрен тазала, эшчән потокларны туплый, ахырда гына драйверне бүлә; соң килгән уятулар ябылган сигналга гына җитә.
- `no_std` + `alloc` ike yul: Başlanğıç `std` feature sistem wäqıt, blok eşçe pool'ı häm standart kitapxana xata añlaştıru birä; başlanğıç feature'lar yağılğaç, sälätätü çitäkçelege, wäqıt tupı häm bilet qırçıu poçtası tuğlı kompilatsiyälänä, şırlı xälät ber dästäslängän slot interfeysı aña taşıla, çirek-metal platformalär `register_bare_tls_hook` kuşlanıp "xäzerge bäyetämä nömere + här bäyetämä slot kürsätkäçe" callback'ın terkäler alä, terkälmägändä bäyetämä 0 eçendäge statik slotqa qire qayta.

## Файллар урнашуы

- `src/lib.rs`: пакет дәрәҗәсендәге гомуми күзәтү һәм ачык интерфейсларны экспортлау.
- `src/task/`: бирем башы, тайпылышлы сылтамалар саны, халәтләр машинасы һәм чыганак бирем тоткычлары.
- `src/slab.rs`: һәр процессор өчен зурлык сыйныфлары буенча бирем урыннары кэшы, 16 KiB битләрен кисү һәм бит дәрәҗәсендәге кире кайтару.
- `src/tls.rs`: процессорга хас халәтләр өчен бердәм урыннар, хост потогына хас урыннар һәм ялан машина урыннары өчен кире чакырулар.
- `src/cold_mutex.rs`: салкын юллар өчен үзара төбәкләү: хост `Mutex` яки ялан машинада бер байтлы спин-көлпә.
- `src/portable.rs`: паниканы туктату, сылтамалар саны ташып чыгуын туктату һәм контрольне кайтару.
- `src/waker.rs`: ике юллы уяту таблицасы, вәкаләтле уятучылар һәм процессорлар арасындагы билет почта тартмалары.
- `src/queue/`: әзерлек боҗрасы, ташып чыккан биремнәр исемлеге, хезмәттәшлекле бюджет һәм процессор контексты.
- `src/sched/`: вакыт кисемтәләре нигезендәге хезмәттәшлекле алдан өстеңкеләү һәм авыртулы гадел чиратлар (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: вакыт тәгәрмәче, йоклау һәм вакыт чиге примитивлары, периодик таймерлар, урынында яңадан урнаштырыла торган `TimerSlot`, 1 Hz кире алу ыргакы (`ReclaimSlot`) һәм уянгач эшләүче ыргак.
- `src/blocking.rs`: ихтыяҗ буенча булдырылган һәм буш торганда чыгарылган блоклану потогы пулы (бары тик `std` өчен).
- `src/blocking_job.rs`: тоткарланучы биремнәрнең типны бетереп берләштерелгән берәмлеге, нәтиҗә өчен бер кыйммәтле урын һәм `BlockingHandle` (нәкъ `std` гына).
- `src/stack.rs`: эшче поток стегының аскы чиген исәпләү (`worker_stack_byte`, нәкъ `std` гына).
- `src/exec/`: башкаручы циклы, системалы сәгать һәм ябылу тәртибе.
- `src/step.rs`: хост вакыйгалар циклы өчен тоткарланмыйча бер адымлы этәргеч күпере (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: өч халәтле төп йоклау очындагы гейтлы `CoreState` һәм атомар операцияләрсез туры уяту дескрипторы `TaskWakeRef`.
- `src/ui_wake.rs`: потоклар арасында очларны берләштерүче хост UI уяту күпере `UiWakeBridge`.
- `src/join.rs`: биремнәрне берләштерү тоткычлары һәм нәтиҗәләрне киңәйтү.
- `src/comb.rs`: бүленешсез `join`, `try_join`, `select` һәм `Either`.
- `src/error.rs`: бирем уңышсыз булу сәбәпләре.
- `examples/exec_loop.rs`: тулы күрсәтмә: чыганак биремнәр булдыру, контрольне кайтару, таймерлар, блоклану һәм ябылганда тазарту.

## Куллану һәм интерфейс

```rust
//! Däğäydärlek mock backend'ta `Executor`nı çitäkläw: täşlätlär torşerü,
//! cooperation yield, sleep, interval häm timeout kötew, ber
//! blok closure'nı yökläw, 1 Hz çağarış hook'ın totaştıru, häm igläç iäğen
//! çığarıwda artkı plan täşläkläre qımçartılğanını kürsätep.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Alınğan çağarış taktların sanağay.
struct TickHook {
  /// Alınğan taktlar sana.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Anıñ future'e taşlanğanda ber bilge qoya.
struct DropProbe {
  /// Tuğ eşçe pot belän urtaq bilge.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Kürsätkän җıyıu qiymätläre.
struct Summary {
  /// Torşerelgän täşläk çığışı, `JoinResultExt` aña oqıla.
  joined: u32,
  /// Iräk kergü yulu aña torşerelgän täşläk çığışı.
  nested: u32,
  /// Yönälgän blok closure çığışı.
  offloaded: u32,
  /// Tamır future uñku wäqıtında alınğan çağarış taktları sana.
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
    // Torşerelgän täşläk qiymät bire alda üçe tapqır yield yasagay.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Iräk kergü yulu bu eşçe potğa kergän kontekstnı kürsätep.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blok closure bäyetämädä tyşta eşli, häm sıqlı aña näticänı xəbär itä.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Här täräp ber takt, ber ük 4 KB wäqıt tupı tämmin itä.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Eçküç sleep çik wäqıttan uzğannıñ östüñ, race berençe timeout bulä.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Qımçartılğän täşläk qire qaytu qiymäte tügel, qımçartu xəbär itä.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Modelleşterelgän wäqıt intervazdan uzğaçan, 1 Hz hook kiterelä.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Artkı plan täşläk monda totaşğay; igläç iäñe taşlau aña qımçartar.
    // Probe future capture'lanagay, şuna räweş itelmeğän täşläk taşlar aña.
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

Тулы күрсәтү `examples/exec_loop.rs` файлында; детерминизм тикшерү аңлатмасында эшли.

## Интерфейс

### Башкаручы

`Executor<D, C = SystemClock>` `std` шартларында дефолт рәвештә системалы сәгатькә бәйләнә һәм бер төп контексты бер этәргеч белән берләштерә; ялангач җиһаз режимында (`not(feature = "std")`) системалы сәгать юк, шуңа күрә `Executor<D, C>` сәгать типын ачыктан-ачык күрсәтергә тиеш. Бер генә генерик гамәл ике төрле җыены да хезмәт итә, ә цикл һәм ябу тәртибе бер тапкыр гына языла.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: тиешенчә системалы сәгать белән (дефолт яки билгеләнгән тәгәрмәч адымы), этәргечнең үз сәгатен яки теләсә нинди сәгать белән төзелә; `new` һәм `with_tick_ns` нәкъ `std` гына кулланыла.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: этәргечне, төп контексты, цикл уяту дескрипторын алу, контекстка керү яки әлеге төпнең `CoreState` йоклау очындагы гейтын алу.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: дефолт төркемдә яки билгеләнгән `SchedGroup` эчендә биремнәр чыгару, шулай ук чиратлану төркеме өлешен билгеләү яки уку.
- `spawn_blocking`, `set_blocking_cfg`: тоткарланучы замыкание тапшыру һәм пул булдырылганчы аның көйләнешен билгеләү; икесе дә нәкъ `std` гына бар.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: сораштыру бюджетын урнаштыру яки уку; `PollBudget` хезмәттәшлекле биремнәр бюджетына һәм кулланучы режимындагы актив сораштыру бюджетына бүленә, `from_mode` исә `PollMode::BusyPoll`ны `MAX_BUSY_POLL_US` (50 µs) чигеннән артмаган әйләнү тәрәзәсенә туры китерә, калган көтү стратегияләре өзелеш бюджетын саклый; `set_backoff_from_profile` җиһаз профилендәге әйләнү һәм урын бирү тирәнлеген глобаль читләштерү көйләнешенә яза.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: 1 Hz кире алу ыргакларын яки тоткарлану тәмамланып кайткач эшкә китәрелә торган уяту коллбэкларын өстәү һәм бетерү.
- `set_ui_wake`, `clear_ui_wake`: `UiWakeBridge` күперен урнаштыру яки бетерү; ерактан уяту вакытында хост UI вакыйгалар циклын берләштереп эшкә китерү һәм һәр `poll_step` башында оч ядросын автоматик яңадан урнаштыру.
- `block_on`: tamır future çitäkläw. Här tüñgeretä irä bäyetämälär aña biletlärnı başta ala, wäqıt tupı häm çağarış taktların algä süyerä, ber cooperation büdçetin bärkärä; ber bäyetämä tiç yul şırlı çiratqa, kötelä torğan bilet yäki tamır uñatışta eş bulğanda igençe tüñgerik turı kirä, öçtegä dä buş bulğanda qına kötä. Taimer yuq häm draivery `has_dirty_reclaim()` yalan bulğanda `None` çeksez blok, illä kiläse çik wäqıt çiklängän kötew. Şırlı buş çirat tikşerew barı tik ozyñlıq sanın oqığay, äzer çılpirnı tikşerme. Wäqıt tupında çik, çağarış hook yäki draivery kilmeğän tüñgerik wäqıt oquşnı satıp çibärä, oquşa kilgän çikkä tota; soñra totaştırylğan çagyştırmaçä çik wäqıtlar häm döri taktları bu oquşnı baştan wäqıt belän yañartıllar, annara absolut wäqıtqa tarkatıllar. Üz draiveryndäge future içendä rekurssiya turı xata birä.
- `poll_step`: локаль бюджет чикләрендә бер раундны тоткарланмыйча алга этәрү; I/O җыю өчен `Duration::ZERO` кулланыла һәм чакыру потогы тоткарланмый, нәтиҗәдә `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` хост UI вакыйгалар циклы киләсе чиратлануды планлаштыру өчен кайтарыла.
- `Clock` һәм `LocalSpawn` кабуллый; җимерү төп тәртип белән сигналны япа, бурычларны кире ала, эшчән потокларны туплый һәм драйверне бүлә.

`SystemClock` `Instant` kilip çığa, oquşa monoton nänosekund, sistem uñku wäqıtın alıp taşağay, barı tik `std` astında birälä. Çirek-metalda çaqrüçı üz `Clock`ın `with_clock` aña kiritä.

### Төп контекст һәм бурычлар

`CoreContext` әзерлек тизмәсен, актив бурычлар таблицасын, вакыт тәгәрмәчнәрен, төп аша билет килгәнләр сандыгын һәм туктау өлешен тотып тора.

- `new`, `with_now_ns`: нульдән яки бирелгән укырудан ясау.
- `enter`: `CoreGuard` юк ителгәнче контекстка керү; `spawn` һәм `spawn_in` дефолт яки билгеләнгән төркемдә биремнәр чыгара; `set_group_share` һәм `group_share` төркем өлешен уку һәм язу.
- `drive_budget`, `drive_until_idle`, `drain_remote`: бер җәмәгать бюджетын үтәү, бушланчыга кадәр эшләү, яки бары тик ерак билетларны эшкәртү.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: вакыт сызыгын алга этәрү һәм сорау; `next_deadline_ns` һәр тапкыр беркетү, аерып салу һәм алга этәрү вакытында яңартыла торган кэштан укый, ә сорау үзе вакыт тәгәрмәч ресурсларын алмый.
- `next_slab_reclaim_ns`: бирем урыннары бушалгач кире алуның киләсе 1 Hz импульсы; кэшланган блоклар булганда гына кайтарыла; сан `u64::MAX`ка җиткәннән соң тагын бер импульс өстәлсә, `None` кайтарыла.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` нәкъ `std` гына бар.

Әзерлек чираты `CoreContext::drive_budget` һәм `has_queued` белән идарә ителә; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` һәм `clear` — crate эчендәге урнаштыру нечкәлекләре. `drive_budget` `DriveStat { polled, has_more }` кайтара. `COOP_BUDGET` — ачык хезмәттәшлекле бюджет; боҗра сыйдырышлыгы, LIFO буенча эзлекле алу чиге һәм даими формалар crate эчендәге урнаштыру константалары булып тора һәм тыштан исемләнергә тиеш түгел.

- Ирекле керү нокталары: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` — хәзерге кергән контекст буенча биремнәр тарату һәм төркем авырлыгын сорау яки үзгәртү.
- Хезмәттәшлекле бирү һәм алдан алу: `yield_now` `YieldNow` кайтарып, бер тапкыр бирә һәм яңадан тәртипкә килтерүне FIFO ягына тапшыра; `maybe_yield` `MaybeYield` кайтарып, вакыт кисәге беткәндә генә бирә; `need_preempt`, `preempt_slice_ns` һәм `set_preempt_slice_ns` һәр үзәкнең хезмәттәшлекле вакыт кисәген укый һәм көйли (килешенгәнчә `DEFAULT_PREEMPT_SLICE_NS`).
- Вазнлы оештыру төркеме: `SchedGroup` (`DEFAULT`, `from_raw`, `as_u8`, `index` белән бергә) төркем номерын билгели, аның югары чиге — `MAX_SCHED_GROUP`, ә килешенгән вазны — `DEFAULT_SHARE`.
- Нуль бүленешле комбинаторлар: `join`, `try_join`, `select` һәм `Either` чакыручының стекында фиксацияләнгән операндлар белән параллель сорашу яки ярыш башкара.
- Вазифа тоткасы: `RawTask` вазифа дәрәҗәсендә оештыруны, юкка чыгаруны, уятуны һәм тоташуны тәэмин итә; `TaskSched` — вазифа белән йөрүче оештыручы килешүе, `TaskHdr` — күләме 56 байтка беркетелгән вазифа башы, ә `current_owner_id` хәзерге потоқның хуҗа номерын кайтара.

`JoinHandle<T>` kötew täşläge tämamlanu xəbärenä FIFO tарафына qarağay iñ yakın uñatış slotına tügel: tämamlanğän täşläkneñ tigez täşläkläre ğadättä ber tüñgeretä tämamana, bärençe tapqır taqşeruçıñ qıpışu aña tağın bloklauır. `JoinHandle<T>` `Future<Output = ExecResult<T>>` añlata, `std` astında bu psevdonim `io::Result<T>` tigez, çirek-metalda bölep-aluğa bäyle bulmağan `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` häm `abort` birälä. `JoinResultExt` näticä östenдә `exec_error`, `is_cancelled`, `is_panicked` häm `unwrap_or_cancel` birä, qımçartıw häm paniknı ayrma itep eşlärgä mömkinlek birä.

### Вакыт

`TimerWheel` — дүрт дәрәҗәле, бит карталы вакыт тәгәрмәче; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` аны урнаштыруны, кире алуны, алга этәрүне һәм тикшерүне колачлый; `SLOT_CNT` һәм `WHEEL_SPAN` — crate эчендәге урнаштыру константалары, `NS_PER_TICK` — ачык стандарт масштаб, ә `NS_PER_TICK_NZ` — масштаб конструкторлары куллана торган аның `NonZeroU64` формасы; `tick_ns` һәм `span_ns` эш вакытындагы масштабны һәм күрсәтелә алган иң озын вакытны хәбәр итә. `WHEEL_SPAN` һәрвакыт масштаб берәмлекләре белән исәпләнә (2²⁴ тибеш), шуңа күрә `span_ns = WHEEL_SPAN × tick_ns`: стандарт очракта 1 ms якынча 4,7 сәгать, 250 µs — якынча 70 минут, 125 µs — якынча 35 минут.

`sleep` һәм `sleep_until` хәтер бүлешмичә, эченә `TimerNode` урнаштырылган `Sleep` кайтара; төен беренче сорашуда ук урынында җайлана, шуңа күрә эчке future әзер була. Беркайчан да сорашылмаган `Timeout` вакыт чиген генә яза, төен төземиле; `node` беренче сорашуга кадәр `None` кайтара. `timeout` һәм `timeout_at` `Timeout<F>` кайтара, вакыт чиге узуы `Elapsed` белән хәбәр ителә; `interval` `Interval` кайтара, ә `tick` период буенча алга бара һәм тупланган тибешләрне үткәреп җибәрә. `Deadline` `Instant` (`std` очрагында гына) яки наносекунд кыйммәтен кабул итә. `TimerSlot` — урынында кабат-кабат `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` һәм `poll_elapsed` белән идарә итәргә мөмкин булган кабат кулланыла торган таймер урыны; шул ук вакыт чигенә яңадан урнаштыру буш гамәл булып кала.

`now_ns`, `now_ms`, `try_now_ns` һәм `try_now_ms` контекстка кергән мизгелдәге монотон сәгатьне укый; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` һәм `try_set_wall_clock_us` (`std` очрагында гына) инерцияле калибрланган Unix дивар сәгатен укый һәм яза.

`register_reclaim`, `try_register_reclaim` һәм `unregister_reclaim` контекстка кергәндә эшләүче 1 Hz кире алу ыргакларын идарә итә, аларның периоды — `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` бер адым эчендә активлаштырылган төеннәр һәм башкарылган ыргаклар санын хәбәр итә. `ReclaimId` хуҗа контекстны һәм буын санлы урын ачкычын теркәй, шуңа күрә ул `!Send`; `ReclaimSlot` хуҗа структурасында RAII ярдәмендә идентик теркәүне һәм деактивацияне идарә итә. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` һәм `WakeHookId` ядро тарафыннан блокланудан кайткач шунда ук башкарыла торган аз ресурслы коллбэкларны идарә итә.

`WeakReclaim<T>` `Rc<T>`-ны зәгъыйфь референска төшереп теркә; кире алу тактысы иянең гомерен озынрак итми: һәр такытта бер тапкыр гына югарырак дәрәҗәгә күчерүне сынап карый, ия азат ителгәндә буш гамәлгә әйләнә, `is_alive` һәм `has_reclaim` икесе дә `false` кайтара, буш кавык нәкъ шуңа таянып чиркә туктап тора. `new` ияне кыера, `is_alive` турыдан-туры тормышлылыкне тикшерә.

Сәгать `u64::MAX` кыйммәтенә җиткәч, киләсе тибеш калмый: кире алу вакыт чиген сорашу `None` кайтара, активлаштыру да вакыт чиге юк дип санала; цикл нуль вакыт чиге белән буш әйләнеш ясамый, ә ыргаклар һәр раундта кабатланмый.

### Туктау өлеше

Blok pool tuğlısıñan `std` feature astında. `BlockingPool` berençe `spawn`'ta berençe eşçe eşçen tözi, `idle_timeout` tan buş bulğan eşçänläre üse çığa.

- `new(cfg)`, `with_wake(cfg, wake)`: конфигурация буенча күпер яса, икенчесе кавык яңарту чыганагы белән килә.
- `spawn`: аңламаны тапшыра һәм `BlockingHandle<R>` кире кайтара.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: саннарыны күзәтү яки өлешне ябу.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: килешенгән югары чик — `DEFAULT_MAX_THREAD`, килешенгән буш тору вакыты — `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` — һәр эшче потоқ беренче вазифасын башлар алдыннан бер тапкыр башкара торган ыргак, килешенгәнчә буш гамәл; платформа аны энергиягә нәтиҗәле үзәкләрне бәйләү яки фон QoSын көйләү өчен куллана ала.
- `BlockingHandle` `Future<Output = io::Result<R>>` кабуллый, `is_finished`, `cancel` һәм `abort` бирә, колланылманы ташлау бурычны кире ала.
- `spawn_blocking`, `try_spawn_blocking` һәм `worker_stack_byte`: хәзерге контекстка замкы җибәрә яки эшче потоқның стек аскы чиген исәпли (кимендә 8 MiB, `RUST_MIN_STACK` кыйммәтенә җавап бирә).

### Төп аша уяту һәм хаталар

- `WakeDrainQueue` һәм `WakeReturn`: `WakeDrainQueue` — хуҗа потоқ ягындагы билет кабул итү почта тартмасы, ә `set_remote_wake` цикллы уяту чыганагын урнаштыра; `WakeReturn` — ерак потоқка тапшырыла торган җитештерүче тоткасы. Үзәкләр арасындагы билетлар бернинди реестр аша үтмичә һәм бикләүсез турыдан-туры вазифада теркәлгән кабул итү почта тартмасы адресына төшә; почта тартмасы буыннар буенча кабат кулланыла, буыны туры килмәгән билетлар җибәрүчегә кире кайтарыла, ә контекст юкка чыккач, алар процесс эчендәге кабат кулланыу пулына кайта.
- `CoreState` һәм `TaskWakeRef`: `CoreState` потоқлар арасындагы йоклау кырыйларын контрольдә тотуны эченә ала һәм `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` белән `CORE_PENDING` дигән дүрт халәт константасын чыгара; `TaskWakeRef` — 8 байтлы, атомар гамәлләр таләп итмәгән турыдан-туры уяту тоткасы, аны хуҗа потоқта төзү, уяту һәм азат итү барысы да атомар булмаган.
- `UiWakeBridge`: платформадагы `UiWakeAdapter` тирәли потоқлар арасындагы уяту сигналларын берләштерә һәм `new`, `adapter`, `is_armed` белән `rearm_latch` тәэмин итә.
- `BareCoreTlsSlot` һәм `register_bare_tls_hook`: `not(feature = "std")` очрагында гына тәкъдим ителә һәм ялангач җиһаз платформаларында һәр үзәк өчен статик урыннар белән коллбэкларны чыгару өчен кулланыла.
- `ExecError`：эшләү бөтерелүен, эшләү коточкыч хәлен, башкаручының җитмәвен һәм башкаручының ябылганын аера; `std` шартларында `std::io::Error`-ка, ә ялангай җиһазда `hio_trait::IoError`-ка әверелә, конкрет сәбәп исә төп система коды кырында кодлана, шуңа күрә `JoinResultExt` бөтерелү белән коточкыч хәлне һаман да аера ала. `TaskWakeRef` 8 байтлы нульле атомар дескрипторны, ә `TaskHdr` 56 байтлы күләмне саклый; икесенең дә зурлыгы компиляция вакытындагы `assert_size!` ярдәмендә ныгытылган.

## Перформанс бәяләве җентекле мәгълүматлары

${ ./bench/detail.md }
