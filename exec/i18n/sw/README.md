# hio_exec

Hio ni kiini cha utelewaji wa kiini-mo. Thredi moja ya mfumo wa operesheni inashika kiini cha utekelezaji kimoja; kazi, kaula ya tayari, gurudumu la muda na puli ya kukangwa zote ziko mamlaka ya thredi hiyo; njia ngumu ya utelewaji haiweki vifunguo, na haitumi amri za atomiki.

Inatoa vichungu vitatu kwa ngazi za juu: kutengeneza na kusema jukumu, kusema jukumu kwa kufuata muda wa mwisho, na kumpa thread za nje ya kiini vitendo vya ukandamizaji. Matukio ya kumaliza yanatuma na drivua ya kuita; hivyo kiini kimoja hiki kinaweza kuendesha juu ya drivua halisi ya jukumu pamoja na kizuizi cha ukarimu cha kumbukumbu.

## Uchunguzi wa Utendaji

${ ./bench.md }

## Sifa Kuu

- Mchakato wa marejeo wenye upendeleo: kichwa cha jukumu cha baibaiti 56 kinatumia mchakato wa kawaida katika thread ya mwenendo; wale tu wanakopwa wakii wa kusema wanaendelea na kuingia na kufuata; kusema ndani, kukopwa na kutoa ni maandishi ya kawaida.
- Nafasi za kazi za kurasa：aina tano za ukubwa kutoka 128 hadi 2048 baiti zinakotwa kutoka kurasa za 16 KiB kwa usawazisho wa 16 baiti; kiini kimoja kinahifadhi mabaka yaliyotolewa, na njia ngumu za kuzalisha na kumaliza zisitumi amri za atomiki, anwani haibadiliki wakati kazi hai; kama mabaka yote ya kurasa kamili yamerudishiwa, kurasa husafirishwa moja kwa moja kwa msambaji wa jumla, na aina ya ukubwa isiyoatumika kwa pindi moja la 1 Hz pia hurejesha mabaka ya hifadhi hadi kurasa, hivyo viini vilivyodumu havishiki kumbukumbu kwa muda mrefu. future zinahitaji usawazisho zaidi ya 16 baiti zinarudi kwenye uwepo wa heap tofauti.
- Awamu ya msingi bila atomiki：msamahi wa future ya msingi ya `block_on` unaweka idadi ya marejeleo na alama ya awamu kwenye seli za kawaida za thredi ya mwenyekiti; awamu ya ndani, nuru na kutoa nafasi hazitumii amri za atomiki; msamahi unayonurushwa kwenye thredi nyingine pekee ndiyo unaboreshwa kuwa marejeleo imara na kuhudumisha mzunguko kupitia sehemu za atomiki. Awamu inayopitia viini inatoka kupitia nafasi moja ya kukamata bila funguo, sio tena kuweka funguo kwa awamu zote; wakati ishara ya kufunga, inasubiri kwanza ishara za kupitia viini zilizoko zikamatisha, kisha marejeleo ya ndani bado yako yakabadilishwe kuwa idadi ya marejeleo imara, na msamahi uliosalia unakusanywa na thredi ya mwisho iliyozitoka.
- Mzunguko wa kuingia mara moja：mtekelezaji kwa kila zunguko hufanya kuingia kwa mazingira mara moja; tikiti za awamu, kusongeza muda na kuanzisha kazi zinarejea kutumia hali moja ya kuingia; zungumo lisilo na timer linaangalia saa kwa lazima kwa pindi la zungumo 64 ili kukusanya saa, na mzunguko wa kutulia au wa ndani tu usitumie saa kila zungumo.
- Kuzunguka lenyewe inayoongozwa na awamu ya mbali：budjeti ya kupumzika inasimuliwa kuwa `SHORT_SPIN_CNT` tu kwa wakati tikiti ilipita kiini kisha kurudi, au future ya msingi inaona awamu ya mbali; kuzunguka kila mara kama hakiipati kazi hupunguzwa nusu. Mzunguko wa I/O wa kiini-mo hivyo hautumii kuzunguka kabla ya kusubiri kati ya kiume, na wakati mtengeneza wa mbali anaporuka, unashikilia awamu inayofuata.
- Kazi haziwezi marejeleo：kazi iliyotokana na mazingira ya kiini inaandika tu namba ya mazingira, kiashiria cha sanduku la kupokea na kizazi; kuzalisha na kutengwa kila moja hupunguza idadi ya marejeleo. Tikiti ya kupitia viini inashuka moja kwa moja kwenye sanduku hilo la kupokea, ikichakata sarufi ya jumla tena. Sanduku la kupokea linarejea kutumwa kwa kizazi, tikiti zilizopita zinarudishwa kwa mtangazi, hivyo msamahi uliosalia hawakiubali kwenye mazingira mapya.
- Wila ya kuthibiti isiyo na utumwaji: mzunguko thabiti wa KB 2 unashikilia kumbukumbu ya L1; kuna nafasi moja ya kusema wa karibuni na mnyororo wa kuongezeka unaoingiliza sehemu za kichwa cha jukumu. Baada ya mawimbi makubwa kugauza, wila hupunguka hadi kiasi thabiti.
- Udaifishaji kwa muda thabiti: wili wa muda wenye mchoro wa vifaa wa viwango vinne vya nafasi 64 unalishia 4 KB, muda wa mwisho hupangiwa kwa kuzungusha mchoro na kuhesabu sifuri za mwisho mara moja, nafasi tupu zote hazipitilizi; pia kuna `TimerSlot` huru inayoweza kurejeshwa mahallile na kughairiwa. `with_tick_ns` inaweza kubadilisha kipimo kuwa 250 µs au 500 µs, mpangilio wa viwango vinne vya nafasi 64 na matumizi ya 4 KB haviathiriki, muda wa jumla unaoonekana hupungua kwa kipimo; muda wa mwisho chini ya kipimo unapita njia ya haraka ya nanosekundi sahihi, ukiruhusiwa muda usisimame, wakati wa kushangana viwango, mfululizo wote wa muda umeisha hupandikishwa upya kwa kikundi, ndani ya nafasi moja FIFO inahifadhiwa. Ughairi kwa kikundi unafanyika mara moja baada ya kuondoa thamani ndogo zilizopo, kudhalilisha upya kwa kila moja.
- Saa ya ukuta na kichwa cha kufungua baada ya kufunguliwa: `now_ns` / `now_ms` hujifunza saa ya monotoniki iliyohifadhiwa kwenye kumbukumbu ya msimamizi wa kila zamu, `wall_clock_us` / `wall_clock_ms` hufanya usahihi wa kuanzisha baadaye ili kuingiza matokeo ya `clock_gettime` mara nyingi; `register_wake_hook` inaruhusu mkusanyiko wa mawasiliano au mashine ya hali kurejista mwitikio wa gharama ndogo baada ya kurejea kutoka kufungua kiini.
- Usimamizi kwa vikundi vya uzito: kikundi cha usimamizi msaidizi huchaguliwa kwa wakati wa utendaji wa wumba uliopunguzwa zaidi, ubadilishaji wa sehemu sasa unatumia kinyume cha namba ya decimal zilizohesabiwa mbele, kuzidisha na kujumlisha mara moja na kusogeza kulia mara moja inatosha kufanya hesabu, hakuna mgawanyo wa namba kamili tena; kila uchunguzi hufanya hesabu kulingana na tofauti ya saa ya ukuta, hesabu ya mara moja inapinga kipande cha ushirikiano kama kiwango cha juu, wakati kiti cha kiini kinapodhihirishwa na mfumo wa operesheni hakuwezi kuhesabiwa kwenye kikundi kilichodhihirishwa; uimara wa kweli ndani ya poll pia unahesabiwa kipande kimoja tu, kwa sababu tayari imehijiri kiini kamili, kazi iliyosimama inapaswa kuwasilishwa kwa pwili ya kusimama; kiini kilichotumwa kikundi cha msaada kinakosa kabisa urejeshaji wa upumzisho.
- Kukusanya kumbukumbu tupu：hook ya kukusanya ya 1 Hz inasonga pamoja na mzunguko; jipya la nafasi, puli ya mifumo au driver zina uwezo wa kurudisha kumbukumbu ya kimwili tupu, bila kazi maalum ya timer; hooks zinasimama kwenye jipya la nzito la nafasi lenye mizizi, kufuta na kuhakiki uhai zote ni muda thabiti, mshikamano wa pindi hurejea kutumia buffer ile ile, wakati wa utulivu haitengenezi tena; aina tupu za nafasi za kazi ziko kwenye pindi hii, na wakati pekee kama kuna mabaka ya hifadhi halisi, muda wa kukusanya unaofuata unakamilika kwa kiwango cha kupumzika.
- Anza polepole puli ya kukangwa：kazi ya kukangwa ya kwanza ndiyo huunda thredi ya kazi, baada ya kupita muda wa kutu thredi hujitoa; kiini chisichotumia uwezo wa kukangwa hakina thredi zilizobaki; matokeo yanarudishwa kupitia njia ya thamani moja bila funguo, upokeaji anapopima hufanya bila funguo, ukaghirizi na kufunga puli zote zikabadilishwa kwa kosa wazi.
- Kupunguzwa kwa mpangilio: kitekelezaji hufunga kwanza kusema mizizi, kisha hutenga majukumu yanayotumika, haifai gurudumu la muda, huunganisha thread za kazi, na hupunguzia drivua kwa mwisho; kisio cha kufuata hushika tu ishara zilizo punguzwa.
- Mnyingina wa `no_std` + `alloc`：sifa ya msingi ya `std` inatoa saa ya mfumo, puli ya thredi za kukangwa na kubadilisha kosa la kitabu cha msingi; baada ya kuzima sifa ya msingi, kiume cha utelewaji, gurudumu la muda na sanduku la tikiti la kupokea vinafungwa kikamilifu, hali ya ndani sasa inabeba kupitia kifaa kinachojumuisha nafasi; mifumo ya bare-metal inaweza kutumia `register_bare_tls_hook` kuwasilisha callback ya “namba ya kiini ya sasa + kiashiria cha nafasi kwa kila kiini”, baada ya kutokuwa na kile kilichowasilishwa, inashuka kwenye nafasi thabiti ya kimwili ya kiini 0.

## Mpangilio wa faili

- `src/lib.rs`: muhtasari wa kiwango cha paki na usafirishaji wa intafesi ya umma.
- `src/task/`: kichwa cha kazi, kiasi cha marejeleo zilizopunguzwa, mashine ya hali na mshambulizi wa kazi ya asili.
- `src/slab.rs`: hifadhi ya nafasi za kazi kwa kiwango cha ukubwa kwa kila kiini, vipunguza vya kurukuba 16 KiB na marejeshi ya kiwango cha kurukuba.
- `src/tls.rs`: nafasi sawa ya hali ya ndani ya kiini, eneo la kiti la mwenyeji na kutekeleza nafasi ya mwinara.
- `src/cold_mutex.rs`: ukingano wa njia baridi: `Mutex` ya mwenyeji au kitufe cha mzunguko cha baiti moja ya mwinara.
- `src/portable.rs`: mlinganyo wa msongo, kusitisha kwa kiasi cha marejeleo kinachozidisha na kurejea kwa kutoa.
- `src/waker.rs`: jedwali la kufungua kwa njia mbili, kifungu cha kufungua kinachotumwa na sanduku la barua za kufungua zinazoelekeza kati ya viini.
- `src/queue/`: mzunguko wa uandishaji tayari, mfululuo wa kufukia, bajeti ya ushirikiano na muktadha wa kiini.
- `src/sched/`: vipande vya muda vya kunyang'anya kwa ushirikiano na foleni ya haki yenye uzani (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: gurudumu la muda, viambajengo vya kulala na kumalizika kwa muda, vipima muda vya mara kwa mara, `TimerSlot` inayoweza kuwekwa upya mahali pake, ndoano ya urejeshaji ya 1 Hz (`ReclaimSlot`) na ndoano ya baada ya kuamshwa.
- `src/blocking.rs`: pwili ya vitufe vinavyosimama vinavyotengenezwa kama inavyohitajika na vinavyotoka ukisimama (tatu `std` tu).
- `src/blocking_job.rs`: kitengo cha kufuta aina cha kazi zinazozuia, sloti ya thamani moja ya matokeo na `BlockingHandle` (kwa `std` pekee).
- `src/stack.rs`: hesabu ya msingi wa rafu ya uzi wa mfanyakazi (`worker_stack_byte`, kwa `std` pekee).
- `src/exec/`: mzunguko wa msimamizi, saa ya mfumo na mpangilio wa kufunga.
- `src/step.rs`: daraja la kuendesha hatua moja lisilozuia kwa mzunguko wa matukio wa mwenyeji (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: lango la ukingo wa usingizi wa kiini cha hali tatu `CoreState` na kishikio cha kuamsha cha moja kwa moja kisichotumia atomiki `TaskWakeRef`.
- `src/ui_wake.rs`: daraja la kuamsha UI la mwenyeji linalounganisha kingo za nyuzi tofauti `UiWakeBridge`.
- `src/join.rs`: mshambulizi wa kuunganisha kazi na kuongezeka kwa matokeo.
- `src/comb.rs`: `join`, `try_join`, `select` na `Either` bila kukodisha.
- `src/error.rs`: sababu ya kushindwa kwa kazi.
- `examples/exec_loop.rs`: muonkoo kamili: kazi zinazozalishwa, kutoa, upanga wa muda, kusimama na usafishaji wa wakati wa kufunga.

## Matumizi na Vifungo

```rust
//! Inendesha `Executor` kwenye backend ya mock thabiti: kuzalisha kazi,
//! kutoa nafasi kwa ushirikiano, kusubiri sleep, interval na timeout, kutumwa nje
//! kizushi cha kukangwa, kuweka hook ya ukusanyaji wa 1 Hz, na kuonyesha wakati mtoaji unapotoweka
//! kazi ya mandhari zikaghairiwa.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Kuhesabu mara ambazo pindi za ukusanyaji zimepokelewa.
struct TickHook {
  /// Idadi ya pindi zilizopokelewa.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Kukuweka alama wakati future inayoihusisha inapopuawa.
struct DropProbe {
  /// Alama iliyojumuishwa na thredi kuu.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Thamani ya mifano zilizokusanywa.
struct Summary {
  /// Matokeo ya kazi iliyozalishwa, yanayosemwa kwa `JoinResultExt`.
  joined: u32,
  /// Matokeo ya kazi iliyozalishwa kupitia kiingilio huru.
  nested: u32,
  /// Matokeo ya kizushi cha kukangwa kilichotumwa nje.
  offloaded: u32,
  /// Idadi ya pindi za ukusanyaji zilizopokelewa wakati future ya msingi inasinzika.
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
    // Kazi iliyozalishwa hutoa nafasi mara tatu kabla ya kutoa thamani.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Kiingilio huru kinashikilia mazingira ambayo thredi hii imeingia.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Kizushi cha kukangwa kinaendeshwa nje ya kiini, na katoa matokeo kupitia mzunguko.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Pindi moja kwa kila mzunguko, zilizotolewa na gurudumu la muda la 4 KB moja.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // sleep ya ndani inazidi muda wa mwisho, hivyo mpinzano unashindwa kwa muda kwanza.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Kazi iliyoghairi huibainisha kughairi badala ya kurudisha thamani.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Baada ya saa ya simbio kuzidi nafasi moja, hook ya 1 Hz hufanyika.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Kazi ya mandhani inasimama hapa; kupuawa mtoaji kighairi.
    // Probe imezuiliwa na future, hivyo kazi isiyopimwa bado itapua.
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

Mfano kamili umeriacho kwenye `examples/exec_loop.rs`, unafanya kazi juu ya kizuizi cha ukarimu cha kumbukumbu.

## Vifungo

### Kitekelezaji

`Executor<D, C = SystemClock>` chini ya `std` hufungwa kwa chaguo-msingi na saa ya mfumo, na kuunganisha muktadha wa kiini pamoja na kiendeshi kimoja; kwenye chuma tupu `not(feature = "std")` hakuna saa ya mfumo, hivyo `Executor<D, C>` lazima itaje aina ya saa kwa uwazi. Utekelezaji mmoja wa jumla hubeba miundo yote miwili, na mzunguko pamoja na mpangilio wa kufunga huandikwa mara moja tu.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: hujenga kwa saa ya mfumo (chaguo-msingi au mdundo maalum wa gurudumu), saa ya kiendeshi chenyewe, au saa yoyote; `new` na `with_tick_ns` zinapatikana chini ya `std` pekee.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: kurudisha kiendeshi, muktadha wa kiini, kishikio cha kuamsha cha mzunguko, kuingia muktadha, au kupata lango la ukingo wa usingizi la `CoreState` la kiini hicho.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Huzalisha kazi katika kundi la chaguo-msingi au `SchedGroup` maalum, na kuweka au kusoma sehemu ya kundi la upangaji.
- `spawn_blocking`, `set_blocking_cfg`: Huwasilisha kifungo cha kuzuia, na kuweka usanidi wake kabla ya kuundwa kwa bwawa; zote mbili zinapatikana chini ya `std` pekee.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Husakinisha au kusoma bajeti ya uchunguzaji; `PollBudget` hugawanyika kuwa bajeti ya kazi shirikishi na bajeti ya uchunguzaji wa shughuli nyingi katika hali ya mtumiaji; `from_mode` huweka `PollMode::BusyPoll` kwenye dirisha la kuzunguka-zunguka lisilozidi `MAX_BUSY_POLL_US` (50 µs), ilhali mikakati mingine ya kusubiri hudumisha bajeti ya kukatizwa; `set_backoff_from_profile` huandika kina cha kuzunguka-zunguka na kujitoa cha wasifu wa maunzi kwenye usanidi wa jumla wa kurudi nyuma.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Huongeza au kuondoa ndoano ya urejeshaji ya 1 Hz au callback ya uamshaji inayochochewa baada ya kusubiri kwa kuzuia kurudi.
- `set_ui_wake`, `clear_ui_wake`: Husakinisha au kuondoa `UiWakeBridge`, na kuunganisha na kuchochea mzunguko wa matukio ya UI ya mwenyeji wakati wa uamshaji wa mbali, na kusakinisha upya lachi ya ukingo kiotomatiki kila `poll_step` inapoanza.
- `block_on`：kuendesha future ya msingi. Kila zungumo kwanza husafisha tikiti za kupitia viini, kusongeza gurudumu la muda na pindi ya ukusanyaji, na kutekeleza zungumo la bahira ya ushirikiano; njia ya kasi ya kiini-mo inasonga moja kwa moja zungumo linalofuata kama jumla ya ndani, tikiti zilizosubiriwa au awamu ya msingi bado zina kazi, na inasubiri tu zote tatu zikiwa tupu. Ikiwa hakuna timer na driver `has_dirty_reclaim()` inatoa uongo, `None` hupelekwa ili kukanga bila kikomo, vinginevyo inasubiri kwa kikomo kulingana na muda wa mwisho uliofanyika karibu. Hukumu ya kupata jumla tupu ya ndani inasoma tu idadi ya urefu, hautabiri mzunguko wa tayari. Zungumo la gurudumu la muda lisilo na muda wa mwisho, lisilo na hook ya ukusanyaji na driver isiyobaki na uchafu linaacha kusoma saa, takwimu inasimama sehemu ambayo ilisongea mara ya mwisho; vifuniko vya uwiano na mizunguko ya mzunguko vilivyoongezwa baadaye kwanza hubadilisha takwimu hiyo kwa saa, kisha vikatiliwa kama muda wa mutamaduni. Kuingia upya kwenye future inayoendesha yenyewe hutoa kosa moja kwa moja.
- `poll_step`: Husukuma mzunguko mmoja wa bajeti ya ndani kwa njia isiyozuia; uvunaji wa I/O hutumia `Duration::ZERO` kikamilifu bila kuzuia uzi unaoitwa, na hurudisha `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` ili mzunguko wa matukio ya UI ya mwenyeji upange upangaji unaofuata.
- Tendea `Clock` na `LocalSpawn`; kutengwa kufunga ishara, kufuta kazi, kujumisha mithiti ya kazi na kutoa driver kwa mpangilio thabiti.

`SystemClock` inatumia `Instant` kama asili, takwimu ni nanosekunde za monotone, zikitolea muda wa hushusho wa mfumo, na inapatikana chini ya `std` pekee. Kwenye bare-metal, mtaka huleta `Clock` yake yenyewe kupitia `with_clock`.

### Muktadha wa Kiini na Majukumu

`CoreContext` hushika wila ya kuthibiti, kundi la majukumu yanayotumika, gurudumu la muda, sanduku ya kuleta ya tikiti za kiini nyingine na pwani ya ukandamizaji.

- `new`, `with_now_ns`: kutengeneza kutoka sifuri au chaguo iliyopewa.
- `enter`: Huingia kwenye muktadha hadi `CoreGuard` iharijiwe; `spawn` na `spawn_in` huzalisha kazi katika kundi la chaguo-msingi au kundi maalum; `set_group_share` na `group_share` husoma na kuandika sehemu ya kundi.
- `drive_budget`, `drive_until_idle`, `drain_remote`: kufanya mzunguko wa bajeti ya ushirikiano, kumwaga hadi ukungu, au kutumia tikiti za nje tu.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Husukuma na kuuliza mstari wa wakati; `next_deadline_ns` husoma akiba iliyosasishwa kila unapowekwa, kuondolewa na kusukumwa mbele; uulizaji wenyewe haukopa gurudumu la wakati.
- `next_slab_reclaim_ns`: Kipigo kinachofuata cha 1 Hz cha urejeshaji wa nafasi za kazi zisizotumika, hurudisha tu ikiwa kuna vizuizi vilivyohifadhiwa; ikiwa thamani imefikia `u64::MAX` na kuongeza kipigo kimoja zaidi kuzidi, hurudisha `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` zinapatikana chini ya `std` pekee.

Kifurushi cha uandishaji tayari hunasishwa na `CoreContext::drive_budget` na `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` na `clear` ni siri za mpangilio ndani ya crate. `drive_budget` inarudisha `DriveStat { polled, has_more }`. `COOP_BUDGET` ni bajeti ya ushirikiano ya umma; uwezo wa mzunguko, kiwango cha juu cha LIFO ya mfululuo na umbo thabiti ni takamari za mpangilio ndani ya crate, hazijaitwa nje.

- Viingilio huru: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` huelekezwa kwa muktadha unaoingia sasa kwa kusambaza kazi na kuuliza au kurekebisha uzito wa kundi.
- Kushiriki na kuchukua nafasi: `yield_now` inarudisha `YieldNow` na kutoa nafasi mara moja, ikisalia upangaji upya upande wa FIFO; `maybe_yield` inarudisha `MaybeYield`, na kutoa nafasi tu wakati kipindi cha muda kinapokwisha; `need_preempt`, `preempt_slice_ns` na `set_preempt_slice_ns` zinasoma na kusanidi kipindi cha kushirikiana cha kila kiini (chaguo-msingi `DEFAULT_PREEMPT_SLICE_NS`).
- Kikundi cha upangaji chenye uzani: `SchedGroup` (ikiwa na `DEFAULT`, `from_raw`, `as_u8`, `index`) huonyesha nambari ya kikundi, ikiwa na kikomo cha `MAX_SCHED_GROUP`, na uzani chaguo-msingi ni `DEFAULT_SHARE`.
- Wachangiaji wasiotumia nafasi: `join`, `try_join`, `select` na `Either` hufanya uchunguzi kwa pamoja au mashindano kwa idadi thabiti ya vipimo kwenye staki ya mtawala.
- Mikanda ya kazi: `RawTask` hutoa upangaji, kughairi, kuamsha na kuunganisha kwa kiwango cha kazi; `TaskSched` ni mkataba wa upangaji unaobeba kazi, `TaskHdr` ni kichwa cha kazi chenye byte 56 thabiti, na `current_owner_id` inarudisha nambari ya mwenyeji wa utiriraji wa sasa.

Kazi ya kuunganisha inayosubiri `JoinHandle<T>` inaandikwa kwenye ukingo wa FIFO na taarifa ya kumalizia badala ya nafasi ya awamu ya karibu: kazi za ngeli ile ile zilizokamilika karibu huwa zikimaliza kwenye zungumo hilo, kuanza kazi ya kutangaza kwanza ingewezeka kufunga tena. `JoinHandle<T>` inategemea `Future<Output = ExecResult<T>>`, chini ya `std` alama hiyo ni `io::Result<T>`, chini ya bare-metal ni `hio_trait::IoResult<T>` isiyoategemea uwepo; inatoa `is_finished`, `cancel`, `detach` na `abort`. `JoinResultExt` kwenye matokeo inatoa `exec_error`, `is_cancelled`, `is_panicked` na `unwrap_or_cancel`, ikiruhusu kughairi na panic kufarukizwa.

### Muda

`TimerWheel` ni wili wa muda wenye mchoro wa vifaa wa viwango vinne, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` huwasi kuweka, kughairi, kusonga na kuuliza; `SLOT_CNT` na `WHEEL_SPAN` ni takamari za mpangilio ndani ya crate, `NS_PER_TICK` ni kipimo ch-msingi cha umma, `NS_PER_TICK_NZ` ni umbo la `NonZeroU64` linalotumika na kitengenezi cha kipimo; `tick_ns` na `span_ns` huripoti kipimo cha uendeshaji na muda mrefu zaidi unaoonekana. `WHEEL_SPAN` daima hupimwa kwa vipimo (2²⁴ mizunguko), kwa hiyo `span_ns = WHEEL_SPAN × tick_ns`: chaguo-msingi 1 ms takriban 4.7 saa, 250 µs takriban dakika 70, 125 µs takriban dakika 35.

`sleep` na `sleep_until` hurarudisha `Sleep` iliyojumuisha `TimerNode`, bila kutenga kumbukumbu; nodi hujengwa mahali pake wakati wa uchunguzi wa kwanza, hivyo future ya ndani huwa tayari, huku `Timeout` isiyowahi kufanyiwa uchunguzi ikiandika tu maelezo ya wakati wa mwisho bila kujenga nodi, `node` hurarudisha `None` kabla ya uchunguzi wake wa kwanza. `timeout` na `timeout_at` hurarudisha `Timeout<F>`, zikirikiza `Elapsed` wakati wa kupita muda; `interval` hurarudisha `Interval`, na `tick` hahatua kwa kipindi huku ikiruka vibarua vilivyosalia. `Deadline` hukubali `Instant` (kwa `std` pekee) au thamani ya nanasekunde. `TimerSlot` ni nafasi ya timer inayoweza kutumiwa tena kwa `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` na `poll_elapsed` mahali pake; kuweka tena wakati wa mwisho uleule ni kitendo cha sifuri.

`now_ns`, `now_ms`, `try_now_ns` na `try_now_ms` zinasoma saa ya monotoni ya muktadha ulioingia sasa; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` na `try_set_wall_clock_us` (kwa `std` pekee) zinasoma na kuandika saa halisi ya Unix iliyosanidiwa kwa njia ya kuchelewa.

`register_reclaim`, `try_register_reclaim` na `unregister_reclaim` zinasimamia hooki za ukombozi za 1 Hz zinazokaa kwenye muktadha, kwa mzunguko wa `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` huiripoti idadi ya nodi zilizozinduliwa na hooki zilizotekelezwa katika hatua moja ya kusukuma mbele. `ReclaimId` hurekodi muktadha wa mwenyeji na ufunguo wa nafasi wenye vizazi, na si `Send`; `ReclaimSlot` hujisimamia kwa RAII ndani ya muundo mwenyeji, ikiweka na kufuta usajili kwa njia ya idempotent. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` na `WakeHookId` zinasimamia callback zenye gharama ndogo zinazotekelezwa mara tu baada ya kukwama kwa kernel kurudi.

`WeakReclaim<T>` hupunguza `Rc<T>` kuwa rejea dhaifu kisha kuwasilisha, mapigo ya kurejesha hayazidi muda wa mwenyekiti: kila mapigo inajaribu kufanya ya juu mara moja tu, mwenyekiti ametoshelezwa wacha inakuwa utenda sifa, `is_alive` na `has_reclaim` zote zinarudisha `false`, mzunguko usiostawi unamuamini bila mwisho kwa sababu hii. `new` huwaacha mwenyekiti, `is_alive` inahakiki maisha moja kwa moja.

Baada ya saa kufika `u64::MAX`, hak

### Pwani ya Ukandamizaji

Puli ya kukangwa kote iko chini ya sifa ya `std`. `BlockingPool` inounda thredi ya kazi ya kwanza mara ya kwanza ya `spawn`, na thredi inayotulia zaidi ya `idle_timeout` hutokaa yenyewe.

- `new(cfg)`, `with_wake(cfg, wake)`: inunda mfululizo kwa muundo, hii inahusisha chanzo cha kumtuma mzunguko.
- `spawn`: kuwasilisha kifungo na kurudi `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: kutazama hesabu au kufunga pwani.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：Kikomo cha chaguo-msingi ni `DEFAULT_MAX_THREAD`, utulivu wa chaguo-msingi ni `DEFAULT_IDLE_TIMEOUT`；`WorkerInit` ni hooki inayotekelezwa mara moja na kila thread ya kazi kabla ya kazi yake ya kwanza, kwa chaguo-msingi haifanyi chochote, na mfumo unaweza kuutumia kuweka uunganishaji wa kiini cha ufanisi wa nishati au QoS ya upakani.
- `BlockingHandle` inatekeleza `Future<Output = io::Result<R>>`, inatoa `is_finished`, `cancel` na `abort`; kupoteza mfungo ni kufuta jukumu.
- `spawn_blocking`、`try_spawn_blocking` na `worker_stack_byte`：Zinatuma closure kwenye muktadha umeingia sasa, au kuhesabu kiwango cha chini cha stack ya thread ya kazi (angalau 8 MiB, kikubali `RUST_MIN_STACK`).

### Kusema Kati ya Viini na Makosa

- `WakeDrainQueue` na `WakeReturn`：`WakeDrainQueue` ni sanduku la kupokea tiketi upande wa thread mwenye dhamana, `set_remote_wake` huweka chanzo cha kuzindua kwa mzunguko；`WakeReturn` ni handle ya mtengeneza inayopewa thread ya mbali。Tiketi zinazovuka kiini huja moja kwa moja kwenye kiashiria cha sanduku la kupokea kwenye rekodi ya kazi, bila kupitia orodha yoyote wala kutumia kufuli；sanduku la kupokea hutumiwa upya kwa kila zama, tiketi ambazo zama zake hazilingani hurudishwa kama zilivyo kwa mtumiaji, na muktadha anapouharibika hurudi kwenye hifadhi ya kutumiwa upya ndani ya mchakato.
- `CoreState` na `TaskWakeRef`：`CoreState` hujumuisha udhibiti wa mipaka ya usingizi kati ya threads, hutoa konstanti nne za hali: `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_NOTIFIED` na `CORE_PENDING`；`TaskWakeRef` ni handle ya kuamsha moja kwa moja ya byeti 8 isiyo na atomiki, uundaji, kuamsha na kurejesha kwenye thread mwenye dhamana vyote ni bila atomiki.
- `UiWakeBridge`：Hujumuisha ishara za kuamsha kati ya threads kuzunguka `UiWakeAdapter` ya mfumo, hutoa `new`、`adapter`、`is_armed` na `rearm_latch`.
- `BareCoreTlsSlot` na `register_bare_tls_hook`：Hutolewa tu chini ya `not(feature = "std")`, kwa ajili ya kuwasilisha sehemu za kimila za kila kiini na callbacks kwenye mazingira ya bare-metal.
- `ExecError`：kutofautisha kughairishwa kwa kazi, hali ya dharura ya kazi, ukosefu wa mtendaji na mtendaji aliyefungwa; chini ya `std` inageuzwa kuwa `std::io::Error`, chini ya utendaji wa moja kwa moja inageuzwa kuwa `hio_trait::IoError`, na sababu mahususi inawekwa katika uga wa msimbo wa awali wa mfumo, hivyo `JoinResultExt` bado inaweza kutofautisha kughairishwa na hali ya dharura. `TaskWakeRef` hudumisha kichango atomiki cha baiti 8, `TaskHdr` hudumisha baiti 56, na vyote viwili vinakodishwa kwa `assert_size!` ya wakati wa kutungua.

## Maelezo ya Uchunguzi wa Utendaji

${ ./bench/detail.md }
