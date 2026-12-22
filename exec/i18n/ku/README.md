# hio_exec

Navoka ajandeyî ya tena-kerne ya hio. Xêla pergala xebatan tena kerneya birîndarê digire; kar, rêzika amade, çerxa demjimêrê û mefrûka astengkirinê hemû ji van xêlan in; rêya germ a ajandeyî ne-qûlk dike, û ne jî fermen atomî derdixe.

Ji qereba serî ve sê tiştan pêşkêş dike: çêkirin û vexwendina kar, vexwendina kar li gorî dema dawî, û dayîna bîrînên girtî bo hilên derveyî kernek. Rûdawanên temamkirinê ji aliyê drîvera bi kar tîner ve têne birîn, lewma heman kernel hem li ser drîvera platforma rastîn kar dike, hem jî li ser paşxaneya ceribana diyarkirî ya tena bîran.

## Nirxandina Performansê

${ ./bench.md }

## Taybetmendiyên sereke

- Hejmartina referansê ya şaşxwestî: Sereka karekî ya 56 bayê di hila bi kar tînerê de hejmarbûna asayî bikar tîne; tena vexwînerên klonkirî yên navberkern li ser hejmarbûna dûr diçin. Vexwandin, klonkirin û berdanîna cihê tena xwendin û nivîsandina asayî ne.
- Slotên karên bi rûpêj: Pênc kategoriya mezinahiyê ji 128 heta 2048 bayt, bi hevsengiya 16 baytan ji rûpêjên 16 KiB parçeyê dikin, her kerne blokên vala di nava hêdî de bihêl dike, rêyên germ ên birêvebirin û qanîbûnê ne fermen atomî derdixin, adres di dema jiyana karê de guherînan nabe; dema blokên tevahî rûpêjê vegerin, rûpêj rasterast dibe ber belavkerê giştî, kategoriya mezinahiyê ku di yek lepta 1 Hz de bi kar nayê jî blokên hêdîkirî dîsa vegerîne rûpêjê, ji ber vê yekê kerneyên valakirî ji bîranînê dirêj nayê girtin. Future-yên ku hevsengiya wê zêdetirî 16 baytan be, vegerin ber belavandina serbixw a birê.
- Xwarbûna kokê bê-atomî: Xwarbera future-a kokê ya `block_on` hejmarandina referansê û bîta xwarbûnê di şûna normal a xêla xwedî de dihêle, xwarbûna navxweyî, kopîkirin û berdan ne fermen atomî derdixin; tena xwarbera ku li xêlek din kopî bûye digihîje referansa xurt û bi polen atomî agahdariya velêyînê dike. Xwarbûna navber-kerne bi slotek çavê bê-qûlk tê şandin, ne ji bo her xwarbûnekê qûlk tê dan; dema nîşana rakirinê tê, pêşî li nîşana navber-kerne ya di nav rê de çav dikin derbas bibe, paşê referansên navxweyî yên manî heta referansa xurt tê hesibandin, xwarberên dereng ji hêla dawî xêlê ku wê berda ve tê vegerandin.
- Yek car veguherandina velêyînê: Drişk her zevrê tena carekê tê nav xala bingehîn, bîletên xwarbûnê, pêşvebirina demê û birêvebirina kar heman rewşa navbûnê ji nû ve bi kar tînin; zevreke bê demjimêrê her 64 zevrê bi hêdî hêdî demjimêra vegerandina bîrê bi kar tîne, velêyînên valakirî an navxweyî ne hê di her zevrê de demjimêrê nexwîne.
- Spîna adaptîf bi xwarbûna dûr: Tena dema bîletek rastîn navber-kerne vegeriya, an future-a kokê xwarbûnek dûr dît, budceya rawestandinê dîsa bo `SHORT_SPIN_CNT` tê danîn; her spînek ku karê wê negihîşt, nîvî tê. Ji ber vê yekê, velêyînên tena-kerne I/O ji ber rawestandina navokê bê spînê tên girtin, û dema hilberînerê dûr spîndarê be, xwarbûna piştre jî digirin.
- Kar referansê nanegirîne: Karên ji xala bingeha kerneyê birêvehatî tena hejmarê xala bingehîn, nîşana semberê û nifşê tomar dikin, çêkirin û berdan her carekê referansê kêmtir digirin; bîletên navber-kerne rasterast li wî semberê digihijin, ne dî li ser tabloya tomarên giştî baskirinê dike. Sember bi nifşan ji nû ve tê bi kar anîn, bîletên qelsbûyî dîsa vegerin şandeke, ji ber vê yekê xwarberên dereng nakevin xala bingeha nû.
- Rêzika amadebûyî ya bê daxwaz: Xeleka 2 KB ya sabît her dem di bîra yekem de mayî ye; carekî din tena yek slotê vexwandina dawî û rêzeke derve ya li gorî qadên sereka karekî heye; dema lêkçûnê derbas bibe, rêzika dîsa li xala sabît vedigere.
- Demkirina bi dema sabît: Dîmendera demê ya çarastî bi 64 şûnên dîmendera bitan bi giştî 4 KB digire; dema dawî ya din bi carekê ji zivirîna dîmendera bitan û jimartina sifirên dawî tê hesabkirin; hemû şûnên vala tên derbaskirin; herwiha `TimerSlot`eke serbixwe heye ku sazkirina li cihê xwe û betalkirina wê dihembûye. `with_tick_ns` dikare pîvanê biguhezîne 250 µs an 500 µs; avahiya çarastî ya 64 şûnan û xerckirina 4 KB bêguher dimînin, lê dema herî dirêj a ku dorvegera tevahî dikare nîşan bide bi kurtbûna pîvanê kêm dibe; demên dawî yên binpîvanî rêya bilez a nanosekondên rast derbas dikin; heta ku dem nehatibe, lîsteya girêdayî bêguher dimîne; dema ku ast bi ast derbas dibe, tevahiya lîsteya demkirî bi komî ji nû ve tê belavkirin; di nav heman şûnê de rêza FIFO tê parastin. Betalkirina komî tenê piştî rakirina nirxa herî biçûk a heyî carekê ji nû ve hesab dike, da ku ji skanîna yek bi yek were dûrketin.
- Saeta dîwarî ya pasîv û hookên piştî hişyarkirinê: `now_ns` / `now_ms` saeta monoton a ku her pêkxîner di her dorvegerê de depokiriye dixwîne; `wall_clock_us` / `wall_clock_ms` bi kalîbrasyona pasîv ji gazîkirinên pergala `clock_gettime` ên pir caran dûr dikeve; `register_wake_hook` dihêle ku komên girêdanan an makîneyên rewşê, li gorî nifşan, paşveçûnên kêm-xerc piştî vegera ji hişyarkirina navokê tomar bikin.
- Rêxistina komên bi giranî: Komên alîkar ên rêxistinê li gorî dema xebata virtual a herî biçûk a piçûkkirî têne hilbijartin; veguhertina parçeyan bi berevajiyên sabît ên pêş-hesabkirî tê kirin, tenê çarpkirin-zêdekirinek û veguhastineke rastê ji bo hesabkirinê bes e, parvekirina tam êdî nêye kirin; di her sondajê de hesab li gorî cudahiya saeta dîwarî tê kirin; sînorê jorîn ê hesabkirina yekcarî parçeya hevkariyê ye; dema ku têra prosesorê ji aliyê pergala xebitandinê ve tê desteserkirin, ew di koma desteserkirî de nayê tomarkirin; astengkirina rast di hundirê `poll`ê de jî tenê wekî yek parçe tê tomarkirin, ji ber ku ew hemû prosesorê bi tenê dagirtiye, karên astengkirî divê ji koma astengkirinê ve werin birêvebirin; prosesorên ku qet koma alîkar bi kar neaniye, vegerandina valahiyê bi tevahî derbas dikin.
- Vegerandina bîra valakirî: Çava vegerandinê ya 1 Hz bi velêyînê pêşve diçe, tabloya slotan, mefrûka tamponê an drişker dikare bi vê yekê bîra fîzîkî ya valakirî vegere, bê bûxurka dema taybet; çav li nav tabloya slotan a tîr bi nifşan tê danîn, vegerandina navxweyî û kontrolkirina zindan her du jî dema sabîtan in, wêneya lepa heman tamponê dîsa bi kar tîne, dema xebata aram neyê belavandin; kategoriya mezinahiyê ya valakirî ya tabloya slotên karan jî li ser vê lepa tê girtin, û tena dema blokên hêdîk ên rastîn hebin, dema vegerandinê ya paşîn di nav sînorê rawestandinê de tê girtin.
- Destpêkirina hêdî ya mefrûka astengkirinê: Tena yekem karê astengkirinê xêla xebatê çêdike, pişta qelsbûna valakirî xêl bi xwe derdikeve, kerneyên ku bihîstina astengkirinê nayên bi kar anîn xêlên mayî nanînin; encam bi kanala yek-arî ya bê-qûlk tê vegerandin, hêlîkar dema lixwekirinê ne qûlk dike, lê û rakirina mefrûkê her du jî wekî xeletiyekî zelal tên hesibandin.
- Girtina rêkûpêk: Çalakker berê girtina vexwandina serî, paşê betalkirina karên çalak, valakirina çerxa demjimêrê, danîna hilên çalak û di dawî de berdanîna drîverê; vexwandinên dereng tena li sînyala girtî dicin.
- `no_std` + `alloc` du rê: Taybetmendiya `std` ya bingehîn demjimêra pergalê, mefrûka xêlên astengkirinê û veguherandina xeletiya kitêba pîvanê peyda dike; pişta valakirina taybetmendiya bingehîn, navoka ajandeyî, çerxa demjimêrê û sembera bîletan bi temamî tên guhertin, rewşa navxweyî niha bi navberekî yekgira ya slotan tê hildan, platformên nakev dikarin bi `register_bare_tls_hook` vegerandina "hejmarê kerneya niha + nîşana slotê ya her kerneyî" tomar bikin, dema tomar nebûyî dîsa digerin ber şûna statîk a navxweyî ya kerneya 0.

## Arasteya pelan

- `src/lib.rs`: Nêrîna giştî ya astê pakêtê û derxistina navgînên giştî.
- `src/task/`: Serê peywirê, jimartina referansan a bi lewg, makîneya rewşan û destika peywirê ya bingehîn.
- `src/slab.rs`: Depoyên şûnên peywirên li gorî çînên mezinahiyê ji bo her prosesorê, parçekirina rûpelên 16 KiB û vegerandina rûpelan.
- `src/tls.rs`: Şûnên yekbûyî yên rewşa her prosesorê, rewşa her têra hostê û paşveçûnên şûnên bêhost.
- `src/cold_mutex.rs`: Muhafaza ya rêyên sar: `Mutex`a hostê an kilîta xwe-bispor a yek-byte ya bêhost.
- `src/portable.rs`: Kêmkirina panîkê, rawestandina ji ber zêdebûna jimartina referansan û vegerandina desthilatdariyê.
- `src/waker.rs`: Tabloya hişyarkirinê ya du-riyê, hişyarkerên deynkirî û qutiya wergirtina tîketên di navbera prosesoran de.
- `src/queue/`: Xeleka amade, lîsteya zêdebûnê, budçeya hevkariyê û konteksta prosesorê.
- `src/sched/`：Pergirtina hevkarî ya periyodên demê û rêzên dadperweriya girankirî (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`：Çerxa demê, pêşgotinên xewê û demderbasbûnê, demdanîna periyodî, `TimerSlot` ku dikare li cihê xwe ji nû ve were sazkirin, qençeya vegerandinê ya 1 Hz (`ReclaimSlot`) û qençeya piştî hişyarkirinê.
- `src/blocking.rs`: Koma têrên astengkirinê ku li gorî pêdiviyê tê afirandin û bi valahiyê tê derxistin (tenê `std`).
- `src/blocking_job.rs`：Yekîneya jêbirina cureyê ji bo karên astengker, şûna yek-nirxî ya encamê û `BlockingHandle` (tenê `std`).
- `src/stack.rs`：Hesabkirina xeta binîn a staka têlên xebatê (`worker_stack_byte`, tenê `std`).
- `src/exec/`: Dorvegera pêkxîneran, saeta pergala û rêza girtinê.
- `src/step.rs`：Pira ajotina yek-gavî ya ne-astengker ji bo çerxa bûyerên mêvandar (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`：`CoreState` bi kontrola peravê ya xewê ya sê-rewşî û `TaskWakeRef`, desteya hişyarkirinê ya rasterast û bê-atomî.
- `src/ui_wake.rs`：`UiWakeBridge`, pira hişyarkirina UI-ya mêvandar ku peravên di navbera têlan de yek dike.
- `src/join.rs`: Destika girêdana peywirê û berfirehkirina encaman.
- `src/comb.rs`: `join`, `try_join`, `select` û `Either` ên bê veqetandina bîranînê.
- `src/error.rs`: Sedemên têkçûna peywirê.
- `examples/exec_loop.rs`: Nîşandana tevahî: peywirên ji dayikbûyî, vegerandina desthilatdariyê, demkirin, astengkirin û paqijkirina dema girtinê.

## Bikaranîn û Rêje

```rust
//! Driştekî `Executor` li ser baxurekî mock a diyar: kar birêvebirinê,
//! dûrxistina hevkarî, lixwekirina sleep, interval û timeout, barandina yek
//! astengkirina girtî, girtina çava vegerandinê ya 1 Hz û nîşandan dema
//! karê paşîn tê lûstikandin.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Hejmarandina caran lepa vegerandinê hatî wergirtin.
struct TickHook {
  /// Hejmara lepa hatî wergirtin.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Dema future-a ku wê hildigire tê berdan, nîşanekê danîn.
struct DropProbe {
  /// Nîşana bi xêla sereke re hevpar.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nirxa ku hate komkirin nîşan dide.
struct Summary {
  /// Deryaya karê birêvehatî, bi `JoinResultExt` tê xwendin.
  joined: u32,
  /// Deryaya karê ku ji navberekî azad birêvehatî.
  nested: u32,
  /// Deryaya girtiya astengkirina hatiye barandin.
  offloaded: u32,
  /// Hejmara lepa vegerandinê ya di dema neşewandina future-a kokê de hatî wergirtin.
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
    // Karê birêvehatî beriya derxistina nirxê sê caran dûr dixe.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Navberekî azad nîşana xala bingeha ku vê xêlê dikeve nav de.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Girtiya astengkirinê derveyî kerneyê dikeve, û bi velêyînê encamê dide.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Her çerxê carekê lept, bi heman çerxa demjimêra 4 KB peyda dibe.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep-a navxweyî zêdetirî dema dawiyê ye, ji ber vê yekê pelîstina demê pêşî qels dibe.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Karê lûstikandî li şûna vegerandina nirxê, lûstikandinê rapor dike.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Pişta demjimêra simulasyonê yek aralîkê derbas bûyî, çava 1 Hz diçalîne.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Karê paşîn li vir rawestiyaye; berdana drişkerê wê lûstik dike.
    // Pêvendiya probe hate girtina future, ji ber vê yekê karê ku lixwe nehatiye dîsa wê ber dide.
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

Nîşandana temam li `examples/exec_loop.rs` ye, li ser paşxaneya ceribana diyarkirî tê meşandin.

## Rêje

### Çalakker

`Executor<D, C = SystemClock>` di bin `std` de bi awayê bingehîn bi saetê sistemê ve tê girêdan û konteksteke navokê bi ajokerê re digihîne hev; di pergala bê-OS ya `not(feature = "std")` de saetê sistemê tune ye, ji ber vê yekê divê `Executor<D, C>` cureya saetê bi awayekî eşkere bide diyarkirin. Heman implementasyona generîk her du awayên avakirinê dihewîne û rêza çerxandinê û girtinê tenê carekê tê nivîsandin.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: bi rêzê bi saetê sistemê (bi awayê bingehîn an bi pîvana çerxê ya diyarkirî), bi saetê ajokerê bixwe an bi saeteke herîkî ava dikin; `new` û `with_tick_ns` tenê di bin `std` de berdest in.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: ajoker, konteksta navokê, desteya hişyarkirina çerxê, ketina kontekstê an jî kontrola peravê ya xewê ya `CoreState` ya wê navokê vedigerînin.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: di koma bingehîn an di `SchedGroup`-a diyarkirî de kar derdixin û parçeya koma veqetandinê datînin an dixwînin.
- `spawn_blocking`, `set_blocking_cfg`: kapanên astengker radikin û berî afirandina komeleyê mîhengên wê datînin; her du tenê di bin `std` de hene.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: budçeya vekolînê saz dikin an dixwînin; `PollBudget` budçeya karên hevkarî û budçeya vekolîna mijûl a rewşa bikarhêner dihewîne, `from_mode` `PollMode::BusyPoll` li pencereyeke xwe-bisporî ya ku ji `MAX_BUSY_POLL_US` (50 µs) zêdetir nabe vediguherîne, lê stratejiyên din ên bendê budçeya qutkirinê diparêzin; `set_backoff_from_profile` kûrahiya xwe-bisporîn û devberdanê ya profîla hardwareyê dinivîse nav mîhengên giştî yên paşveçûnê.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: qençeyên vegerandinê yên 1 Hz an jî fonksiyonên vegerandina hişyarkirinê yên piştî vegera bendana astengker zêde dikin an jê radikin.
- `set_ui_wake`, `clear_ui_wake`: `UiWakeBridge` saz dikin an jê radikin; dema hişyarkirina dûr bûyerên çerxa UI-ya mêvandar yek dike û di destpêka her `poll_step` de qeflên peravê bi xweber ji nû ve saz dike.
- `block_on`: future-a kokê dide riya. Her zevrê pêşî bîletên navber-kerne vala dike, çerxa demjimêrê û lepa vegerandinê pêşve dibirre, zevrêke budceta hevkarî ye; rêya zû ya tena-kerne dema ku di rêzika navxweyî, bîletên li pey an xwarbûna kokê hîn kar hebe rasterast tê zevra paşîn, tena dema her sê vala bin hêlî dike. Bê demjimêr û dema drişker `has_dirty_reclaim()` neçawa be, `None` tê xwestin bê dawî astengkirin, ne jî li gorî dema dawî ya nêzîktirîn bi sînor hêlî dike. Bîra rêzika vala ya navxweyî tena hejmarê dirêjahiyê dixwîne, ne lîsteya amade bask dike. Zevrêke çerxa demjimêrê bê dema dawî, bê çava vegerandinê û drişker paç nebe, xwendina demjimêrê diguherîne, xwendin li cihê dawî pêşvebirînê radiweste; piştî vê dema dawiyê ya girêdanî û lepa periyodîk pêşî bi demjimêrê wê xwendinê nû dike, paşî dixe dema mutleq. Di nav future-a xwe drişker de vegerî dibe xeletiyekê rasterast.
- `poll_step`: bi awayekî ne-astengker yek çerxa budçeya herêmî pêş dixe; berhevandina I/O bi awayekî hişk `Duration::ZERO` bi kar tîne û têla gazîker asteng nake; `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` vedigerîne da ku çerxa bûyerên UI-ya mêvandar veqetandina carê din birêve bibe.
- `Clock` û `LocalSpawn` dide; valakirin bi rêzeke sabît sînyala digire, karekî betal dike, hilên çalak danî dike û drîvera berdidide.

`SystemClock` bi `Instant` wekî xala destpêkê, xwendin nêsoyên monotonîk e, dema neşewandina pergalê derxist, tena li jêr `std` peyda dibe. Li ser nakev, alîkara bi `with_clock` xwe `Clock` dide.

### Navxeyna Kernek û Kar

`CoreContext` rêzika amadebûyî, tabloya karên çalak, çerxa demjimêrê, sandoka şîretên navberkern û hoka girtî di dest de dike.

- `new`, `with_now_ns`: ji sifirê an ji nirxê diyarkirî ve çêdike.
- `enter`: heta hilweşandina `CoreGuard` têketina kontekstê berdewam dike; `spawn` û `spawn_in` di koma bingehîn an koma diyarkirî de kar derdixin; `set_group_share` û `group_share` parçeya komê dixwînin an datînin.
- `drive_budget`, `drive_until_idle`, `drain_remote`: yek budçeya hevkarî çalak dike, heya valahiya tê, an tena şîretên dûr dixe.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: xeta demê pêş dixin û dipirsin; `next_deadline_ns` ji bîra pêşgirtî ya ku di her girêdan, betal kirin û pêşxistinê de tê nûkirin dixwîne, lê xwe-pirsîna wê çerxa demê deyn nagire.
- `next_slab_reclaim_ns`: demeke pêşîn a 1 Hz ji bo vegerandina şûnên kar ên vala ye û tenê dema blokkên bîrê hene encam dide; dema xwendin gihîştiye `u64::MAX` û lêzêdekirina demeke din bibe zêdebûn, `None` vedigerîne.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` tenê di bin `std` de hene.

Lîsteya amade ji aliyê `CoreContext::drive_budget` û `has_queued` ve tê ajotin; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` û `clear` hûrguliyên avahiyê yên hundirê crate-yê ne. `drive_budget` nirxa `DriveStat { polled, has_more }` vedigerîne. `COOP_BUDGET` budçeya hevkariyê ya giştî ye; kapasîteya xelekê, sînorê kişandina LIFO ya rêzkirî û şêweyên sabît hemû sabîtên avahiyê yên hundirê crate-yê ne û ji derve bi nav nayên zanîn.

- Deriyên azad: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` ji bo derxistina kar û pirsîn an guhertina giraniya komê li gorî konteksta ku niha tê ketin hatine amadekirin.
- Radestkirina hevkarî û desteserkirin: `yield_now` nirxa `YieldNow` vedigire, carekê dest ji kar berda û ji nûve rêzkirinê dide aliyê FIFO; `maybe_yield` nirxa `MaybeYield` vedigire û tenê dema ku parçeya demê qet bibe dest ji kar berda; `need_preempt`, `preempt_slice_ns` û `set_preempt_slice_ns` parçeya dema hevkarî ya her navikê dixwînin û mîheng dikin (bi awayê bingehîn `DEFAULT_PREEMPT_SLICE_NS`).
- Koma rêzkirina bi giranî: `SchedGroup` (ku `DEFAULT`, `from_raw`, `as_u8` û `index` dihewîne) hejmara komê nîşan dide; sînorê wê `MAX_SCHED_GROUP` e û giraniya wê ya bingehîn `DEFAULT_SHARE` e.
- Kompozîtorên bê veqetandin: `join`, `try_join`, `select` û `Either` li ser staka bangkerê bi hejmareke sabît a operasyonan bi hevre vedikolin an jî di pêşbirkê de encamê digirin.
- Desthilatên peywirê: `RawTask` rêzkirin, betalkirin, hişyarkirin û girêdana di asta peywirê de peyda dike; `TaskSched` peymana rêzkirinê ye ku peywir bi xwe re digire, `TaskHdr` serê peywirê yê sabît ê 56 baytan e, û `current_owner_id` hejmara xwediyê têra xwe ya niha vedigire.

Karê hêlîna `JoinHandle<T>` bi agahdariya qanîbûnê li aliyê FIFO tê danîn ne li slotê xwarbûna dawî: bi gelemperî karan heman astê ku hatine qanîkirin di heman zevrê de diqedin, pêşî lûtika kirinê tena wê dîsa asteng dike. `JoinHandle<T>` `Future<Output = ExecResult<T>>` ji bo hildibin, li jêr `std` wê nîşana `io::Result<T>` ye, li ser nakev ji bo `hio_trait::IoResult<T>` ya bê girêdana belavandinê ye; `is_finished`, `cancel`, `detach` û `abort` peyda dike. `JoinResultExt` li ser encamê `exec_error`, `is_cancelled`, `is_panicked` û `unwrap_or_cancel` peyda dike, da ku lûstikandin û panîk ji hev cuda bên birêvebirin.

### Demjimêrkirin

`TimerWheel` dîmendera demê ya çarastî ya dîmendera bitan e; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` sazkirin, betalkirin, pêşxistin û pirsînê digirin nav xwe; `SLOT_CNT` û `WHEEL_SPAN` sabîtên avahiyê yên hundirê crate-yê ne; `NS_PER_TICK` pîvana bingehîn a giştî ye; `NS_PER_TICK_NZ` forma wê ya `NonZeroU64` e ku avakerên pîvanê bi kar tînin; `tick_ns` û `span_ns` pîvana dema xebatê û dema herî dirêj a nîşandarî ragihînin. `WHEEL_SPAN` her tim bi pîvanan tê jimartin (2²⁴ pikosekond), ji ber vê yekê `span_ns = WHEEL_SPAN × tick_ns`: bi awayê bingehîn 1 ms nêzîkî 4.7 saetan e, 250 µs nêzîkî 70 deqîqeyan e, 125 µs nêzîkî 35 deqîqeyan e.

`sleep` û `sleep_until` nirxa `Sleep` ya di nav xwe de `TimerNode` dihewîne vedigirin, bêyî ku bîranîn veqetînin; girêk di dema vedîkolîna yekem de li cihê xwe tê avakirin, ji ber vê yekê future-a navxweyî amade ye, `Timeout` ku qet nayê vedîkolîn tenê ravekirina dema dawî dinivîse û girêk ava nake, û `node` berî vedîkolîna xwe ya yekem `None` vedigire. `timeout` û `timeout_at` nirxa `Timeout<F>` vedigirin û dema derbasbûyî bi `Elapsed` ragihînin; `interval` nirxa `Interval` vedigire, `tick` li gorî çerxê pêş ve diçe û qonaxên komkirî derbas dike. `Deadline` `Instant` (tenê `std`) an jî nirxa nanosekondan qebûl dike. `TimerSlot` cihê timerê yê ji nûve bikaranînê ye ku dikare li cihê xwe bi rêzê `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` û `poll_elapsed` were kirin; dema ku heman dema dawî ji nûve tê mîhengkirin, ev operasyon bêbandor in.

`now_ns`, `now_ms`, `try_now_ns` û `try_now_ms` dema monoton a niha ya konteksta têketinê dixwînin; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` û `try_set_wall_clock_us` (tenê `std`) saeta dîwarî ya Unixê ya bi awayê dereng tê kalîbrekirin dixwînin û dinivîsin.

`register_reclaim`、`try_register_reclaim` û `unregister_reclaim` hookên vegerandina 1 Hz yên dikevin nav kontekstê bi rê ve dibin; navbera wan `RECLAIM_INTERVAL_NS` e. `TimerStat { fired, reclaimed }` di her pêşveçûnekê de hejmara girêkên aktîvkirî û hejmara hookên pêkhatî ragihîne. `ReclaimId` konteksta xwedî û mifteya slotê bi nifşê xwe tomar dike, û `!Send` e; `ReclaimSlot` di struktureya mêvandar de bi RAII qeydkirina idempotent û betalkirina destruktorê bi rê ve dibe. `register_wake_hook`、`try_register_wake_hook`、`unregister_wake_hook` û `WakeHookId` callbackên kêm-barê yên ku piştî vegera blokkirina kernelê yekser tên pêkanîn bi rê ve dibin.

`WeakReclaim<T>` `Rc<T>`-yê daketîna referansa nerm dike û piştre qeyd dike, perava vegerandinê jiyanê xwedîkarê dirêj nake: her pîştek tena carekê hewl dide referansê bilind bike, dema xwedîkar hatibe berdan dibe çalakiya vala, `is_alive` û `has_reclaim` her du jî `false` vedigerînin, çerxa bêkar li gorî vê bi bêdawî rawestîne. `new` xwedîkarê pak dike, `is_alive` rasterast jiyanê kontrol dike.

Piştî ku saet digihîje `u64::MAX`, qonaxeke din tune ye: pirsîna demsînorê vegerandinê `None` vedigere; aktîvkirin jî wek bê demsînor tê hîs kirin, çerx bi sifir û ji demê derbas nabe, û hook jî di her dorê de dubare nayên pêkanîn.

### Hoka Girtî

Mefrûka astengkirinê bi tevahî li jêr taybetmendiya `std` e. `BlockingPool` tena di yem `spawn` de xêla yekem a xebatê çêdike, xêlên ku ji `idle_timeout` zêdetir vala bûn bi xwe derdikevin.

- `new(cfg)`, `with_wake(cfg, wake)`: li gorî daneyan havzê çêdike, ya duyem jî çavkaniya bichandinê ya çerxê bi xwe ve tîne.
- `spawn`: kapa birin û `BlockingHandle<R>` vedigere.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hejmaran bi çavdîrî dike an hoka digire.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: sînorê bingehîn `DEFAULT_MAX_THREAD`, dema bêçalakî ya bingehîn `DEFAULT_IDLE_TIMEOUT` e; `WorkerInit` hook e ku her têla kar berî peywira xwe ya yekem carekê pêk tîne, bingehîn bê tevdan e, lê platform dikare wê ji bo girêdana navokên bikêr an QoS-a paşxaneyê bi kar bîne.
- `BlockingHandle` `Future<Output = io::Result<R>>` dide; `is_finished`, `cancel` û `abort` pêşkêş dike; desteka avêtinê karekî betal dike.
- `spawn_blocking`、`try_spawn_blocking` û `worker_stack_byte`: closurean radikin nav konteksta ku niha tê têketin, an jî sînorê jêrîn ê staka têlên kar hesab dikin (herî kêm 8 MiB, bersivdayî `RUST_MIN_STACK`).

### Vexwandina Navberkern û Çewtî

- `WakeDrainQueue` û `WakeReturn`: `WakeDrainQueue` qutiya wergirtina biletan e li aliyê têla xwedî, û `set_remote_wake` çavkaniya hişyarbûna çerxî saz dike; `WakeReturn` destê hilberîner e ku tê dayîn têla dûr. Biletên di navbera navokan de rasterast dikevin nîşanderê qutiya wergirtinê ya tomarê peywirê; ne ji tu lîsteya qeydê derbas dibin û ne jî kilît tê danîn. Qutiya wergirtinê li gorî nifşê ji nû ve tê bikaranîn; biletên ku nifşê wan li hev nayê, bê guhertin vedigerin aliyê şandînê, û dema kontekst tê hilweşandin, vedigerin nav depoya ji nû ve bikaranînê ya hundirê pêvajoyê.
- `CoreState` û `TaskWakeRef`: `CoreState` kontrolkirina perava xewê ya di navbera têlan de digire nav xwe û çar sabîtên rewşê `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_NOTIFIED` û `CORE_PENDING` derdixe; `TaskWakeRef` destê hişyarbûnê yê 8 bayt, bê-atomî û rasterast girêdayî ye; avakirin, hişyarbûn û berdanê li têla xwedî hemû bê-atomî tên kirin.
- `UiWakeBridge`: li dora `UiWakeAdapter` a platformê sînyalên hişyarbûnê yên di navbera têlan de yek dike û `new`、`adapter`、`is_armed` û `rearm_latch` pêşkêş dike.
- `BareCoreTlsSlot` û `register_bare_tls_hook`: tenê di bin `not(feature = "std")` de têne pêşkêşkirin; ji bo platformên bare-metal, slotên statîk ên her çekirkekê û callbackan belav dike.
- `ExecError`：di navbera betalkirina peywirê, tirsandina peywirê, nebûna pêkîner û girtina pêkîner cudahiyê çêke; di bin `std` de veguherîne `std::io::Error`, di rewşa bê makîneyê de veguherîne `hio_trait::IoError` û sedema taybet di qada koda pergala bingehîn de kod bike, ji ber vê yekê `JoinResultExt` hîn jî dikare betalkirin ji tirsandinê cuda bike. `TaskWakeRef` destkefta sifir-atomî ya 8 baytan diparêze, `TaskHdr` 56 baytan diparêze; her du jî bi `assert_size!` ya di dema derbirînê de hatine sabîtkirin.

## Detayên Nirxandina Performansê

${ ./bench/detail.md }
