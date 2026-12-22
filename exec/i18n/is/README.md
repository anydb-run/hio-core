# hio_exec

Ein-kjarna skilgreiðiskerfi hio. Eitt OS-þráð eigur sér framkvæmdarkjarna að einum; verkefni, reiðubúðir hringir, tíma-hringir og blokkpölar tilheyra einum þráð; hiti vegur tilskipunar læst ekki og sendir ekki atómískar skipanir.

Það veitir þremur hlutum upp úr: fæða og vekja verkefni, vekja verkefni samkvæmt frestsíma, og senda stöðvandi kall yfir kjarnahlutaþráði. Ljúsnarburðir eru sendar inn af stýranda kallarans, svo sá sami kjarni getur keyrt bæði á raunsamstæðum stýrum og á hreinni minni áreiðanlegu prófunarbakenda.

## Úrreikningsprófun

${ ./bench.md }

## Kjarnaeiginleikar

- Hliðvönduð vísunartala: 56 byggja verkefnahaus notar venjulega tölu í eigandahlutaþráð; aðeins yfir-kjarna klónaðir vekjarar nota fjarlægja tölu; staðbundin vöknun, klónun og úthöld eru venjulegar les- og skrifagerðir.
- Síðað verkefnasláð: Fimm stærðarhlutir frá 128 til 2048 bítum, skorðaðir að 16 bíta og klipptir úr 16 KiB síðum; hvern kjarna eiga hleipur slóðir í búri; hiti vegur fæðingar og enda sendir ekki atómískar skipanir; slóð breytist ekki í líftíma verkefnis. Þegar allir hlutar heilrar síðu eru skilaðir, skilar hún henni beint heildaruppdelara; stærðarhlutur sem er ónotaður í einn 1 Hz slátt hlutar sendir búrhlaða aftur á síðu, þannig að lausir kjarnar halda ekki minni of lengi. Futurs sem krefjast hliðrunar yfir 16 bíta halla að sjálfstæðri hauruppdelingu.
- Atómílaus ræðuvöktun: Vaki `block_on` ræðufuturs leggur atvísunartölu og vöktunarbita í venjulegum einingum eigsmanþráðar; staðbundin vöktun, klónun og leysing gefa ekki frá sér atómískar skipanir; aðeins vaki sem er klónaður í annan þráð er hækkaður í sterka atvísun og boðar lykkjuna með atómískum reit. Milli-kjarna vöktun sendist í gegnum láslaust hákusslód, og hver vöktun þarf ekki lengur lés; við loka-signal bíður kerfið fyrst eftir því að innlengd milli-kjarna boð séu lokið, breytir síðan efnandi staðbundnar atvísunir í sterka atvísunartölu, og seint komnir vaka eru uppgripnir af þeim þráð sem losar síðast.
- Ein skipti innleiðslulykkja: Framkvæmdari notar aðeins eina samhengis-innleiðslu á hverri umferð; vaki-atkvæði, tíma-afl og verkefna-stjórning deila sömu innleiðslustöðu; umferð án stöðugra mælara sýnir tíma með hægri sýnatökun á 64 umferða bil; laus eða hreint staðbundin lykkjur kalla ekki lengur tíma á hverri umferð.
- Fjarvöktun-stýrður aðlagaður snúningsviki: Stöðvunarmagn endurstillist í `SHORT_SPIN_CNT` aðeins þegar atkvæði raðlega kemur til baka milli kjarna eða ræðufutur sér fjarvöktun; ef vinnu er ekki náð við hvern snúning er hann hálfaður. Hrein ein-kjarna I/O lykkja snýr því núll sinnum áður en kjarnabíð, en þegar fjarstaddur framleiðandi sendir sprett nýtir hún næsta vöktun strax í för.
- Verkefni haldar ekki atvísunum: Verkefni sem er fætt í kjarna-samhengi skráir aðeins samhengisnúmer, innskrúfspeila og kynslóðartölu; fæðing og leysing minnka atvísunartölu aðeins einu sinni; milli-kjarna atkvæði fellur beint í innskrúf, án þess að skoða heildar skráningarsafn. Innskrúf er endurnytt eftir kynslóð, útrunnið atkvæði skilstilbaksendingaraðil og seint komnir vaki skrifast því ekki í nýtt samhengi.
- Reiðubúnaröð án úthalds: 2 KB fastur hringur í L1 geymslu, plús einn nýlegstur vöknunarslétt og einn innkomandi ofurröð sem endurnýtir verkefnahaussvið; þegar hvíli endar snýst röðin aftur í fastan stöðugleik.
- Fastur tími í tímasetti: Fjögurra stiga 64-rása bitamyndartíðarhjóll tekur 4 KB samtals; næsti frestur er ákvörðaður í einu skrefi með snúningi bitamyndarinnar og teljingu á lokanúllum, en allar tómar rásir eru slepptar. Auk þess er boðinn sjálfstæður `TimerSlot` sem hægt er að endurhleða og afnema á staðnum. `with_tick_ns` getur stillt kvarðann í 250 µs eða 500 µs; fjögurra stiga 64-rásaruppbyggingin og 4 KB notkunin haldast óbreyttar, en lengsti tími sem heill hringur nær styttest eftir kvarðanum. Frestir undir kvarðanum keyra á nákvæmri nanosekúndufastleið; áður en frestur er kominn er keðjan ósnert. Við kast yfir kaskáða er heill frestalistinn endurdreiftur í einu, en FIFO-röðin innan sömu rásar er varðveitt. Flokkað afnám kalla aðeins einn endurreikning eftir að minnsta gildið hefur verið fjarlægt, til að forðast endurteknar raðskoðanir.
- Lát veggklukka og króki eftir vöknun: `now_ns` / `now_ms` lesa monotóna klukkuna sem skilvirk búfærsla hvers hringjar geymir; `wall_clock_us` / `wall_clock_ms` nota láticaðu stillingu til að forðast ofháa tíð í `clock_gettime` kerfisauðfærslum. `register_wake_hook` gerir tenglasafni eða ástandsvél kleift að skrá ódýrt afturkall, tengt við kynslóð, sem keyrir þegar kjarninn kemur aftur frá vöknun.
- Vigtað hópskipting: Hjálparhópurinn velur besta möguleika út frá minnsta sköluðu sýndkeyrslutíma. Umreikningur hlutdeilda notar nú fyrirfram reiknaðar fasttölusniðar andhverfur; ein margföldun-samlagning og ein hægri hliðrun nægir til notkunarmælingar án heiltöludeilingar. Við hverja könnun er mæling byggð á muninum á veggklukkunni; einstök mæling takmarkast við samvinnusneið. Tími sem stýrikerfið forrémar kjarnþráð er ekki skráður hjá forrémda hópnum. Raunveruleg lokuðun innan `poll` skilar einnig aðeins einni sneið, þar sem þráðurinn hefur þegar einhleyst allan kjarnann og lokunarverkefni ætti að vera í lokunarsafninu. Kjarnar sem aldrei hafa notað hjálparhóp sleppa alveg yfir endurstillingu við tómstund.
- Lausri minni uppgögnun: 1 Hz uppgögnunshákur fer með lykkjuna; slóðatöflur, búflutur eða stýribúðir geta notað hann til að skila lausu efnaminni, án sérstakrar stöðugra mælaverkefni; hákur er geymdur í þétt slóðatöflu með kynslóðartölu; afskráning og tilvistarskoðun eru fast tímamál; slátta-skjámynd deilir sömu búflut og á stöðugum rekstri er ekki lengur ásett; lausri stærðarhlutar verkefnasláðatöflunnar eru einnig tengdir þessari slátt, og næsta uppgögnunartími er innifalið í stöðvunarmarki aðeins ef búrhlaðir eru til.
- Hæg ræðsla blokkpals: Fyrsta blokk-verkefnið stofnar vinnuþráð; eftir lausri yfirfærslutíma er þráðurinn sjálfum af; kjarnar sem ekki nota blokk-mögn geyma ekki eftirþráði; niðurstaða kemur innan ólæsa einu gildi kanals; bíðandi hringur án lá, og frelsun og pals-lokun eru hvort tveggja skilgreindar villur.
- Raðað lokaða: keyrill lokar fyrst rót-vöknum, síðan hleypir af völdum verkefnum, hreinsar tímafljót, safnar vinnuthráðum, og loks leysir upp stýrum; seint komið vöknun hittir aðeins lokaða boð.
- `no_std` + `alloc` tvívegar: Sjálfgefinn `std` eiginleiki veitir kerfisrátt, blokk-þráðapals og staðalbiblíótu villugjör; þegar sjálfgefinn eiginleiki er lokaður, skilgreiðiskerfi, tíma-hringur og atkvæðainnskrúf kóðar heill; staðbundin ástand berst í gegnum eitt samstillt slóðagátt; berja plátforma getur skráð „núverandi kjarnanúmer + slóðarpeila fyrir hvern kjarna" afvöfnun með `register_bare_tls_hook`; ef engin afvöfnun er skráð fellur til innbyggðra stöðugra slóðar kjarna 0.

## Skráröðun

- `src/lib.rs`: Yfirfærsla paksins og útflutningur opinberra viðmóta.
- `src/task/`: Verkefnahaus, halli tilvísunartalna, ástandsvél og upprunaleg verkefna-hönd.
- `src/slab.rs`: Búfærsla verkefnarása eftir stærðarflokki á hverjum kjarna, 16 KiB síðublokkir og endurheimt á síðustigi.
- `src/tls.rs`: Sameiginleg rás fyrir kjarnasérstakt ástand, hýsandi þráðasérstakt og rásarafturkall á berum vélbúnaði.
- `src/cold_mutex.rs`: Köld leið víxlunar: `Mutex` hýsandi kerfis eða einbæta snúningalás á berum vélbúnaði.
- `src/portable.rs`: Samþjöppun við paník, stöðvun við yfirflæði tilvísunartalna og tilbæting við að gefa af sér kjarnann.
- `src/waker.rs`: Tvíleiðis vöknunartöflu, lánaðir vöknarar og miðlaskápur yfir kjarna.
- `src/queue/`: Tilbúinn hringrás, yfirflæðiskeðja, samvinnubýrði og kjarnasamhengi.
- `src/timer/`: Tíðarhjóll, svefn- og frestursviðgerðir, tímasettar endurtekningar og endurheimtakrókar.
- `src/blocking.rs`: Lokuð þráðasafn sem er búið til þegar þörf krefur og fjarlægist við tómstund (aðeins `std`).
- `src/exec/`: Skilvirks hringrás, kerfisklukka og lokaðaröð.
- `src/join.rs`: Handföng fyrir tengingu verkefna og útvið þátta.
- `src/comb.rs`: `join`, `try_join`, `select` og `Either` án minnisúthlutunar.
- `src/error.rs`: Ástæður verkefnasigra.
- `examples/exec_loop.rs`: Fullkomið sýnishorn: afleidd verkefni, að gefa af sér kjarnann, tímasetning, lokuð aðgerð og hreinsun við lokun.

## Notkun og mörk

```rust
//! Drifar `Executor` á áreiðanlegri mock bakenda: fæðir verkefni,
//! samvinnu-áfræming, bíður `sleep`, `interval` og `timeout`, losar
//! blokk-lambda, skráir 1 Hz uppgögnunsháka, og sýnir hvernig
//! bakgrunnsverkefni eru frelsað við afgerð framkvæmdara.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Telur fjölda móttekna uppgögnunarslátt.
struct TickHook {
  /// Fjöldi móttekna slátt.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setur vísun þegar framtíðin sem heldur því er fjarlægð.
struct DropProbe {
  /// Vísun deild með aðalþráð.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Gildi sem sýnir safn.
struct Summary {
  /// Útganga fædds verkefni, lesin með `JoinResultExt`.
  joined: u32,
  /// Útganga verkefns fædds með frjálsu inngangi.
  nested: u32,
  /// Útganga losaðs blokk-lambda.
  offloaded: u32,
  /// Fjöldi uppgögnunarsláttar sem er móttaken í dvalatíma ræðufuturs.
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
    // Fætt verkefni áfræmir þrisvar áður en það gefur frá sér gildi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Frjálsur inngangur vitnar í samhengið sem þessi þráð innleiðir.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokk-lambda keyrir utan kjarna og skilar niðurstöðu með lykkjunni.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Einn sláttur á hvern tíma, veittur af sama 4 KB tíma-hringi.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Innri `sleep` rúmar lokað, þannig keppnítími rún fyrst.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Frelsað verkefni skilgreinir frelsun frelsun en ekki gildi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Eftir að líkistímur fer yfir einn bil, losar 1 Hz hákur.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Bakgrunnsverkefni stoppar hér; að fjarlægja framkvæmdara frelsar það.
    // Vistun er hagnýtt af framtíð, þannig óhringi verkefni fjarlægir það samt.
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

Fullkomin sýning er í `examples/exec_loop.rs`, keyrð á áreiðanlegu prófunarbakenda með hreinni minni.

## Mörk

### Keyrill

`Executor<D, C = SystemClock>` er ónafngreint `ExecutorWithClock<D, C>` undir `std` og tengir kjarna-samhengi og stjórnbandi; berjaplatformur hefur engan kerfisrátt, þannig `Executor<D, C>` þarf skýrt tíma-gerð. Einn almennur röðunarhlutur ber báða byggingarstílana; lykkja og loka-röðin er aðeins einu sinni kóðuð.

- `new`, `with_driver_clock`, `with_clock`: Byggt með kerfisrátti, stjórnbanda eigin tíma eða hvaða tíma sem er; `new` er aðeins fáanlegt undir `std`.
- `driver`, `ctx`, `local_wake`, `enter`: nemandi stýrum, kjarnasamhengi, hliðarvöknunartölv, eða fara inn í samhengi.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: Fæðir verkefni, sendir in blokk-lambda, stillir uppsetningu áður en pals er stofnað; seiri tvö eru aðeins undir `std`.
- `set_poll_budget`, `poll_budget`: Setur eða les hringtímaramma; `PollBudget` skiptist í samvinnu-verkefnaramma og notendastöðu-þranga hring ramma; `from_mode` skilgreinir `PollMode::BusyPoll` sem snúningsvindu ekki ofar 50 µs, aðrir bíðstíðir halda krossmótunarmarki.
- `register_reclaim`, `unregister_reclaim`: bæta eða fjarlægja 1 Hz uppgjörðahooki.
- `block_on`: Drifar ræðufutur. Hver umferð hreinsar fyrst milli-kjarna atkvæði, hleður tíma-hring og uppgögnunarslátt, keyrir einn samvinnu hringtímaramma; ein-kjarna hröðvegur fer beint í næstu umferð þegar staðbundin hring, óþrang atkvæði eða ræðuvöktun hefur vinnu, og bíður aðeins ef öll þrjú eru tóm. Án stöðugra mælara og þegar stjórnbandi `has_dirty_reclaim()` er ósatt, er `None` skilgreint ótakmarkað blokk; annars takmarkað bíð eftir næstu loka. Staðbundin tóm hring prófun les aðeins lengdartölu, skynjar ekki reiðubúinn hring. Umferð án loka, án uppgögnunsháka og óhrein stjórnbandi sleppir tímalæs; læsing stendur á seinasta afl-stöðu. Seinni loka og tímabil-umferðir frysta fyrst læsingu með tíma og skilgreina síðan sem algengt tíma. Endurkall inni framtíð sem framkvæmdari sjálfur drífur skilgreinir villu beint.
- Útfærir `Clock` og `LocalSpawn`; eyðing lokar boðum, hleypir af völdum verkefnum, safnar vinnuthráðum og leysir upp stýrum í festi röð.

`SystemClock` notar `Instant` sem upphafspunkt; læsing er einræðar nán sekúndur, án kerfis dvala, veittur aðeins undir `std`. Á berja plátforma skilar kallaand í eigin `Clock` með `with_clock`.

### Kjarnasamhengi og verkefni

`CoreContext` heldur reiðubúnaröð, virkum verkefnatöflum, tímafljóti, yfir-kjarna reiðsögn pósthólf og stöðvunarpösl.

- `new`, `with_now_ns`: byggir frá núlli eða með gefnum mælingu.
- `enter`: fara inn í samhengi þar til vörður eyðist; `spawn` skiptir verkefni.
- `drive_budget`, `drive_until_idle`, `drain_remote`: keyra hlið af samstarfsfjöldi, keyra þar til laust, eða vinna aðeins fjarlægir reiðsögn.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Aflar og spyr tímalín; `next_deadline_ns` les hleypur sem er frystur við hverja festingu, uppgjörð og afl; spurningin sjálf lendir ekki tíma-hring.
- `next_slab_reclaim_ns`: Næsti 1 Hz uppgögnunarsláttur fyrir lausri verkefnasláðir, skilgreindur aðeins ef búrhlaðir eru til.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` eru aðeins til þegar `std` er til staðar.

Tilbúna röðin er stýrð af `CoreContext::drive_budget` og `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` og `clear` eru innri uppbyggingaratriði í crate. `drive_budget` skilar `DriveStat { polled, has_more }`. `COOP_BUDGET` er opinber samvinnubýrði; hringrúm, hámark samfelldra LIFO-töku og föst lögun eru öll innir uppbyggingarfasta í crate og bera ekki nafn fyrir utan crate.

`spawn_local` og `try_spawn_local` fæða verkefni í núverandi innleiðslu samhengi; `yield_now` áfræmir einu sinni og sendir endurröðun að FIFO enda. `RawTask` veitir verkefnastig tilskipun, frelsun, vöktun og tengingu; `TaskSched` er skilgreining tilskipara sem verkefni ber með sér; `TaskHdr` er fasti 56 bæra verkefna-höfuð; `current_owner_id` skilar eiginmannúmer núverandi þráðar.

Samvinnuverkefni sem bíður við `JoinHandle<T>` er raðað á endingu við vöktun á FIFO enda frelsun en ekki nýjasta vöktunslód: verkefni á sömu stigi sem frammistaðir fer oftast í sömu umferð; að keyra samvinnu fyrst veldi bara aftur blokk. `JoinHandle<T>` tekur eftir `Future<Output = ExecResult<T>>`; undir `std` er ónafngreint þessu `io::Result<T>`, á berja plátforma er dettan `hio_trait::IoResult<T>` án uppsetningar; veitir `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` veitir `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel` á niðurstöðu, þannig frelsun og ógn geta verið greindar.

### Tími

`TimerWheel` er fjögurra stiga bitamyndartíðarhjóll; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` og `next_deadline_ns` ná yfir festingu, afturköllun, framdrif og fyrirspurn. `SLOT_CNT` og `WHEEL_SPAN` eru innir uppbyggingarfasta í crate; `NS_PER_TICK` er opinn sjálfgefinn kvarði og `NS_PER_TICK_NZ` er `NonZeroU64`-formið sem kvarðagerðir nota. `tick_ns` og `span_ns` skila núverandi kvarða keyrslutíma og lengsta tíma sem hægt er að tákna. `WHEEL_SPAN` er alltaf talað í kvarðaeiningum (2²⁴ taktum), þannig að `span_ns = WHEEL_SPAN × tick_ns`: sjálfgefið 1 ms samsvarar um 4,7 klst., 250 µs um 70 mín. og 125 µs um 35 mín.

`sleep` og `sleep_until` skila `Sleep` með innskráðu `TimerNode`, án minnisuppsetningar; hnútur er forritaður á staðnum við fyrsta hring; þannig `Timeout` þar sem innri framtíð er reiðubúin og aldrei hringur skrifar aðeins lokatíma lýsingu, byggir ekki hnút; `node` skilar `None` áður en fyrsti hringur. `timeout` og `timeout_at` skila `Timeout<F>`, óttar skila `Elapsed`; `interval` skilar `Interval`, `tick` keyrir eftir tíma og sleppir undirliggjandi sláttar. `Deadline` tekur við `Instant` (aðeins `std`) eða nán sekúnda læsing.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` stjórna 1 Hz endurheimtakrókum sem skráðir eru í samhengið, með tímabilinu `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` skilar fjölda hnúta sem virkjast í einu framdrifi og fjölda krókanna sem keyrðir eru. Skráning fer fram í það samhengi sem kallinn kemur inn í eða í samhengi sem `Executor`/`CoreContext` nefnir. `ReclaimId` sem skilað er skráir eigandasamhengið og rásarlykil með kynslóð; hann er `!Send`: afskráning leitar aðeins að eiganda, óháð því hvaða samhengi nú er virkt; eftir að eigandi eyðist skilar þetta `false`.

`WeakReclaim<T>` lækkar `Rc<T>` í veika tilvísun áður en skráð, auka-takt lengir ekki líftíma eiganda: hver takt reynir aðeins að upphæfa einu sinni, þegar eigandi er sleppt verður engin aðgerð, `is_alive` og `has_reclaim` skila báðir `false`, biðhringur stendur óendanlega þar með. `new` pakkar eiganda, `is_alive` skoðar lifun beint.

### Stöðvunarpösl

Blokk-pals er heill staðsettur undir `std` eiginleika. `BlockingPool` stofnar fyrsta vinnuþráð við fyrsta `spawn`; þráðar sem liggja lausir lengur en `idle_timeout` skrifa sjálfir út.

- `new(cfg)`, `with_wake(cfg, wake)`: búa til pól eftir stillingum, seinni kemur með vökunarupprunur fyrir hringinn.
- `spawn`: skila daga og skilar `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: athuga tölur eða loka pösl.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: Sjálfgefinn takmark `DEFAULT_MAX_THREAD`, sjálfgefinn lausri `DEFAULT_IDLE_TIMEOUT`; `worker_init` er hákur sem hver vinnuþráð keyrir einu sinni áður en fyrsta verkefni, sjálfgefið engin aðgerð; plátforma getur notað til að setja orkusparna kjarnatengingu eða bakgrunns QoS.
- `BlockingHandle` útfærir `Future<Output = io::Result<R>>`, veitir `is_finished`, `cancel` og `abort`; fjarlægging tölvinn afsagnir verkefnið.
- `spawn_blocking` og `try_spawn_blocking`: skila daga í núna innfarin samhengi.

### Yfir-kjarna vöknun og villur

`WakeDrainQueue` er seðakassi á eigandahlið þráðs, `set_remote_wake` setur inn vökunarupprunur fyrir hringinn; `WakeReturn` er framleiðanda handfang sem gefið er fjarþræðinum.

Miðlar milli kjarna falla beint á miðlaskápavísun verkefnaskrár, án þess að fara í gegnum neina skráningartöflu eða nota læsingu. Miðlaskápurinn er endurnýjaður eftir kynslóð; miðlar sem samsvara ekki kynslóðinni eru sendir beint aftur til sendanda, þannig að seinkaðir vöknarar skrifa ekki í nýtt samhengi. Þegar samhengið eyðist fer miðlaskápurinn aftur inn í endurnýjunarsafnið fyrir ferlið í stað þess að afskrá hann.

`ExecError` greinir milli verkefnafrelsunar, verkefna-ógnar, vanskilda framkvæmdara og loka framkvæmdara; undir `std` er breytt í `std::io::Error`, á berja plátforma í `hio_trait::IoError`, með skýrðum orsökum kóðaðum í upphaflegri kerfisvísisreiti; `JoinResultExt` getur því samt greint frelsun frá ógn. `TaskWakeRef` heldur 8 bæra atómílausar vistun, `TaskHdr` heldur 56 bæra, bæði fastsett með kóðatíma `assert_size!`.

## Úrreikningsprófun – smáatriði

${ ./bench/detail.md }
