# hio_exec

Cerrynt cynlawnrhaglen crich-singl hio. Mae gwifren gosod system yn rheola cric gweithredu unigol; tasgau, ciawau parod, olwyni amser a chychwyn blocio i gyd yn perthyn i'r gwifren honno. Nid oes lachau yn y llwybr poeth cynlawnrhaglen, nac yn rhagor o gorchediadau atomig.

Mae'n darparu tri pheth i'r haen uwch: creu a gwywo tasgau, gwywo tasgau yn ôl dyddiad cau, a throsglwyddo galwadau blocio i fyny i fyny hreadiau all-graidd. Mae digwyddiadau cwblhau yn cael eu mwyto gan gyrchwr y galwodd, felly gall y meichell unaf redeg ar gyrchwr platfform go iawn neu ar gefndir prawf penderfynol mewn cof ar ben ei ben.

## Arholiad Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Cyfrif nifer cyfeirio gwrthrychu: mae pen tasg 56 o bytiau yn defnyddio cyfrif arferol ar y thread perchen; dim ond gwyboddion a glofonir gwasg craidd sy'n mynd trwy gyfrif gwyfannol, ac mae gwywo lleol, clofonio a rhyddhau i gyd yn darlleniadau a chlyweidiau arferol.
- Sloti tasg tudalennog: deg dosbarth maint o 128 i 2048 eiliw wedi'u cysoni at 16 eiliw o dudalennau 16 KiB; storiad anghynnil ar gyfer pob cric. Nid oes gorchymyn atomig yn y llwybr poeth arfer ac gweithredu. Nid yw cyfeiriadau yn newid yn ystod oes tasg; pan gaiff pob slot tudalen ei ail-drefnu, caiff y dudalen ei chael yn dunion gan yr adnodydd clyd; dosbarth maint sydd heb ei ddefnyddio am un dae 1 Hz hefyd yn gwrthdroi sloti storiad at dudalennau, fel na chadwa cric anghynnil storioff am amser hir. Ad-dro ffrwd sydd yn gofyn am gysoniad dros 16 eiliw at adnodiad stac annibynnol.
- Deffryd cridd llais: mae deffrydwr ffrwd cridd `block_on` yn gosod cyfrif cyfeiriad a chof deffryd mewn uned gyffredinol gwifren y perchen; nid oes gorchymyn atomig ar deffryd lleol, clymri na chael; dim ond deffrydwr wedi'i glunio i gwifren arall sy'n codi at gyfeiriad cryf ac yn hysbysu drwy faes atomig. Mae deffryd traws-gric yn cael ei derbyn trwy slot croch llais, hebddig lachau ar bob deffryd; wrth dorri, aros hyd nes i signal croch traws-gric yn ystod gael ei gwblhau, yna trosi cyfeiriadau lleol sy'n aros i gyfrif cyfeiriad cryf; caiff deffrydwr hwyr ei ail-drefnu gan y gwifren olaf sydd yn ei gael.
- Gwefr unigol gweithredu: mae'r gweithredydd yn gwneud dim ond un gwefr gweithrediad ymgynllus pob cyfnod; mae tocyni deffryd, symud amser a gyrru tasgau'n aildefnyddio yr un sefyllfa wefr. Cyfnod heb deffryd amser yn samplio cloc yn araf bob 64 dae; cylch anghynnil neu lleol pur yn bellach ddim yn galw cloc pob cyfnod.
- Cylchdro addasyddol a dderfynwyd gan ddeffryd gell: dim ond pan gaiff tocyn gwirioneddol traws-gric ei ddiswyddo, neu bod ffrwd cridd yn gwybod am ddeffryd gell, caiff swyddfa oedi ei ailosod i `SHORT_SPIN_CNT`; os ddim gwaith i'w gael, mae pob cylchdro yn lleihau i hanner. Felly mae cylch I/O crich-singl pur yn bellach heb gylchdro cyn aros y cerrynt, ac yn dal yr ad-drefnu nesaf ar gyfleoedd cynhyrchydd gell.
- Tasgau heb gyfeiriad: tasgau wedi'u deillio drwy gylch cyd-destun cric yn cofnodi dim ond rhif cyd-destun, pwyntydd mewnblwch a genhedigaeth; un cyfrif cyfeiriad llai ar greu ac ar dderfyn; tocyn traws-gric yn mynd yn union i'r mewnblwch hwnnw, heb sbarduno cofrestr clyd. Mae'r mewnblwch yn cael ei aildefnyddio fesul genhedigaeth; tocyni ddiweddari'n dychwelyd at y anfonwr, felly nid yw deffrydwr hwyr yn ysgrifennu i gylch cyd-destun newydd.
- Cwdd barod ddim-cydrannu: cylch sefydlog 2 KB sy'n aros mewn cyledd L1, yn ogystal â sloc gwywo diweddaraf a rhestr gorymddel mewntrwsiadol a ddefnyddia maes pen tasg; ar ôl i'r lledbwynt faddau, mae'r cwdd yn dychwelyd at ei lwyth sefydlog.
- Amserleniad amser sefydlog: mae olwyn amser map bit pedair lefel gyda 64 lle yn meddiannu cyfanswm o 4 KB; caiff y prif amser terfyn nesaf ei gyfrifo unwaith drwy gylchdroi'r map bit a chyfrif seroedd ar y pen, gan neilltuo pob lle gwag; ceir hefyd `TimerSlot` annibynnol y gellir ei hail-osod yn lle a'i diddymu. Gall `with_tick_ns` newid y graddfa i 250 µs neu 500 µs, heb newid y drefn pedair lefel 64 lle na'r meddiannu 4 KB; mae hyd y cyfnod y gall y gylchred gyfan ei gynrychioli'n lleihau gyda'r graddfa; mae prif amseroedd terfyn is-graddfa'n defnyddio llwybr cyflym nanosecondau manwl; cyn iddynt ddod i ben, nid yw'r rhestr gysylltiedig yn cael ei chymhwyso, ac wrth gysylltu rhwng lefelau, caiff y rhestr gyfan a ddaw i ben ei hailddosbarthu'n swmp, gan gadw trefn FIFO o fewn yr un lle. Ar gyfer diddymu swmp, dim ond ailgyfrifiad unwaith sy'n cael ei wneud ar ôl tynnu'r gwerth lleiaf cyfredol, gan osgoi ail-sganio pob un.
- Cloc wal mympwyol a hwgiau ar ôl deffro: mae `now_ns` / `now_ms` yn darllen y cloc monotonig a gachir gan y gweithredydd ym mhob cylchred; mae `wall_clock_us` / `wall_clock_ms` yn defnyddio cyfeiriadu mympwyol i osgoi galwadau system `clock_gettime` aml; mae `register_wake_hook` yn caniatáu i gronfeydd cysylltiadau neu beiriannau cyflwr gofrestru gweithredyddion ôl-ymadawedd isel-cost ar ôl i'r craidd ddychwelyd o deffro, yn ôl genedlaeth.
- Trefnu grwpiau wedi'u pwysoli: mae grwpiau trefnu cymorthol yn dewis yn ôl yr amser rhedeg rhithwir lleiaf wedi'i graddio; mae cyfrwng cyfran yn defnyddio gwrthdro pwynt sefydlog wedi'i ragcyfrifo, un lluosi-ychwanegu a symud un i'r dde ar gyfer cyfrif, heb rannu cyfanrifau bellach; mae pob ymholiad yn cyfrif yn ôl gwahaniaeth cloc wal, gyda chyfrif unwaith wedi'i gyfyngu gan y darn cydweithredol; ni chânt amser y mae'r system weithredu'n cymryd drosodd nwdiau craidd i'r grŵp a gymryd drosodd; mae rhwystriad go iawn o fewn `poll` hefyd yn cael ei gofnodi fel un darn yn unig, gan fod y tasg wedi meddiannu'r craidd yn llwyr, ac y dylai tasgau rhwystredig fod wedi'u pasio i'r gronfa rwystredig; mae craiddau nad ydynt erioed wedi defnyddio grwpiau cymorthol yn neilltuo ailosod gwag yn gyfan gwbl.
- Adennill storioff anghynnil: croch adennill 1 Hz yn symud gyda'r cylch; gellir gan tabl slot, pool buffr neu gyrru ad-drefnu storioff eang anghynnil drwyddi, heb dasg taimr bersonol; mae crochi wedi'u cadw mewn tabl slot dwys â genhedigaeth, difrestru a gwirio bywyd yn amser cyson, llun dae yn aildefnyddio'r un buffr, dim adnodiad mewn gweithrediad sefydlog; mae dosbarth maint anghynnil tabl slot tasg hefyd yn dangos ar y dae hon, ac yn bellach dim ond pan fo sloti storiad go iawn y caiff amser adennill nesaf ei gynnwys mewn terfyn cylchdro.
- Cychwyn blocio anarfer: dim ond y dasg blocio gyntaf sy'n creu gwifren gweithiwr; ar ôl terfyn amser anghynnil, mae gwifreni'n gorffwys eu hunain; cricio nad oes defnydd o allu blocio heb wifreni ar ôl; caiff canlyniad ei drefnu trwy sianel un-gwerth llais; nid yw ymchwiliad y arosydd yn lachau; canslo a chau pool yn cael eu trosi i wall clir.
- Cau trefnus: mae'r gweithredwr yn cau'r gwybodd gwreiddiol yn gyntaf, yna yn canslo tasgau gweithredol, yn clario'r olwyn amser, yn cyfuno threadiau gweithredu, ac yn olaf yn rhyddhau'r gyrchwr; gwybodd hwad yn cwympo ar arwydd wedi cau yn unig.
- `no_std` + `alloc` dau olwyn: mae nodwedd `std` rhagosodol yn darparu cloc system, cychwyn gwifren gweithiwr blocio a chyfieithu gwall llyfrgell safonol; ar ôl cau nodweddion rhagosodol, mae cerrynt cynlawnrhaglen, olwyn amser a mewnblwch tocyni yn cael eu cynnyn llawn, mae cyflwr lleol bellach yn cael ei gludo gan rhyngwyneb slot unedig, gall platfformi metel craidd ddefnyddio `register_bare_tls_hook` i gofrestru ad-alsgawn "rhif cric presennol + pwyntydd slot pob cric", os heb ei gofrestru, dychwelyd i slot statig fewnol cric 0.

## Trefediad ffeiliau

- `src/lib.rs`: drosolwg lefel pecyn ac allfori rhyngwynebau cyhoeddus.
- `src/task/`: pen tasg, cyfrif cyfeirnodau gwalltlog, peiriant cyflwr a chlytiau tasg crai.
- `src/slab.rs`: cacho lleoedd tasg pob craidd yn ôl dosbarth maint, torri i ddarnau 16 KiB a hailgylchu ar lefel tudalen.
- `src/tls.rs`: lleoedd unffurf ar gyfer cyflwr lleol craidd, cyfeirnodau lleol nwdiau gwesteiwr a gweithredyddion ôl-daliad lleoedd modur nofio.
- `src/cold_mutex.rs`: cyd-fuddioldeb llwybr oer: `Mutex` gwesteiwr neu gloi troelli un byte modur nofio.
- `src/portable.rs`: cydgyfeirio panig, terfynu ar orlifo cyfrif cyfeirnodau a thynnu'n ôl i roi'r craidd.
- `src/waker.rs`: tablau dwy-lwybr i ddeffro, defroddwyr benthyg a blwch derbyn tocynnau rhwng craiddau.
- `src/queue/`: cylch tasgau barod, rhestr ffoi, cyllideb gydweithredol a chyd-destun craidd.
- `src/sched/`: Cymrynu cydweithredol sliwtiau amser a chwarter haeddiannol (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: Olwyn amser, egwyddorion cysgu a thymor amser, amserlen cylchredol, `TimerSlot` a all ei ailosod yn lle, croch adferol 1 Hz (`ReclaimSlot`) a chroch ar ôl gadael cysgu.
- `src/blocking.rs`: gronfa nwdiau rwystredig a grëir ar alw ac a adawir pan fo'n wag (dim ond `std`).
- `src/blocking_job.rs`: Uned didoli math tasg rhwystrol, slot gwerth sengl ar gyfer canlyniadau a `BlockingHandle` (`std` yn unig).
- `src/stack.rs`: Cyfrifiad tlwg isaf stack gwresen gweithredu (`worker_stack_byte`, `std` yn unig).
- `src/exec/`: cylchred gweithredydd, cloc system a drefn cau.
- `src/step.rs`: Pont gyrru cam sengl rhwystrol ar gyfer cylch digwyddiadau gwedd (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: Giatgofnodi egwyddor tri stat cysgu craidd `CoreState` a llawr gwybu uniongyrchol dim atomig `TaskWakeRef`.
- `src/ui_wake.rs`: Pont gwybu Rhyngwyneb Defnyddiwr gwedd ar draws gwresen gydag uned egwyddor `UiWakeBridge`.
- `src/join.rs`: clytiau cysylltu tasgau ac ehangu canlyniadau.
- `src/comb.rs`: `join`, `try_join`, `select` ac `Either` heb alocau.
- `src/error.rs`: rhesymau methiant tasg.
- `examples/exec_loop.rs`: arddangosiad cyflawn: tasgau deilliadol, rhoi'r craidd, amserleniad, rwystredigaeth a glanhau wrth gau.

## Defnydd a rhyngwyneb

```rust
//! Cyrru `Executor` ar gefn mwg gwirion: deillio tasgau,
//! gwastraff cydweithredol, aros ar sleep, interval a timeout, dadorolli
//! cau blocio, gosod croch adennill 1 Hz, a dangos pan fo
//! tasg cefndir yn cael ei chanslo.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Cyfrif nifer y daleu adennill a dderbynnir.
struct TickHook {
  /// Nifer y daleu a dderbynnir.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Gosod baner pan gaiff y ffrwd sy'n ei dal ei chael.
struct DropProbe {
  /// Baner wedi'i rhannu â'r gwifren brif.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Gwerth i'w casglu yn y dangos.
struct Summary {
  /// Allbwr dasg wedi'i deillio, darllen drwy `JoinResultExt`.
  joined: u32,
  /// Allbwr dasg wedi'i deillio drwy fynedfa rhydd.
  nested: u32,
  /// Allbwr cau blocio wedi'i dadorolli.
  offloaded: u32,
  /// Nifer y daleu adennill a dderbynnir tra bod y ffrwd cridd yn cysgu.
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
    // Mae tasg wedi'i deillio'n gwastraffu tair gwaith cyn gwerth.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Mae'r fynedfa rhydd yn pwyntio at y cyd-destun mewn i'r gwifren hon.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Mae'r cau blocio'n gweithredu allan o'r cric, a chan y cylch yn dychwelyd y canlyniad.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un dae bob cyfnod, darparwyd gan yr un olwyn amser 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Mae'r cysgu mewnol yn treisio'r terfyn amser, felly mae'r gwrthryfel yn amseru'n gyntaf.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Mae tasg wedi'i chanslo'n adrodd canslo yn hytrach nag allbwr.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Ar ôl i'r cloc modelio gyrraedd cyfnod arall, mae croch 1 Hz yn cael ei chymeryd.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Mae tasg cefndir yn oedi yma; caiff ei chanslo wrth dorri'r gweithredydd.
    // Mae'r prawfwr wedi'i gipio gan y ffrwd, fychan tasg heb ei ymchwilio yn dal yn ei chael.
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

Gweler dangosad lawn yn `examples/exec_loop.rs`, wedi'i redeg ar gefndir prawf penderfynol.

## Rhyngwyneb

### Gweithredwr

Mae `Executor<D, C = SystemClock>` wedi'i gysylltu i gloc system yn rhagosodol o dan `std`, gan gyfuno cyd-destun craidd a gyrrwr gyda'i gilydd; mewn amod metel gwag (`not(feature = "std")`), nid oes gloc system, felly rhaid i `Executor<D, C>` roi math cloc yn eglur. Mae un gweithredu cyffredin yn cymryd y ddwy adeilad, ac mae trefn y cylch a'r cau yn cael eu hysgrifennu unwaith yn unig.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: adeiladu â gloc system (rhagosodol neu radd olwyn benodol), cloc y gyrrwr ei hun neu gloc arferol; mae `new` a `with_tick_ns` ar gael o dan `std` yn unig.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: cyfadd y gyrrwr, cyd-destun craidd, llawr gwybu cylch, mynediad i gyd-destun, neu gael giatgofnodi egwyddor cysgu `CoreState` y craidd hwnnw.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: cynhyrchu tasg yn y grŵp rhagosodol neu `SchedGroup` benodol, a gosod neu darllen cyfran grŵp amserlen.
- `spawn_blocking`, `set_blocking_cfg`: cyflwyno clos rhwystrol a gosod ei gosodiad cyn crëo'r pŵl; mae'r ddau o dan `std` yn unig.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: gosod neu darllen budget polisi; mae `PollBudget` yn rhannu budget tasg cydweithredol a budget polisi brys gofod defnyddiwr, mae `from_mode` yn adlewyrchu `PollMode::BusyPoll` i fynediad curo nad yw'n rhoi dros `MAX_BUSY_POLL_US` (50 µs), tra mae stratega aros eraill yn cadw'r budget toriad; mae `set_backoff_from_profile` yn ysgrifennu dyfnder curo a goroedi proffil offer i'r fformlen adfer byd-eang.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: ychwanegu neu ddileu croch adferol 1 Hz neu adalw gwybu sy'n cael ei datgyfeirio ar ôl dychwelyd o aros rhwystrol.
- `set_ui_wake`, `clear_ui_wake`: gosod neu ddatgosod `UiWakeBridge`, uned egwyddor gwyboddau gwedd ar ôl gwybu pell, ac ailosod y lathes egwyddor yn awtomatig wrth ddechrau pob `poll_step`.
- `block_on`: cyrru ffrwd cridd. Mae pob cyfnod yn gwlan y tocyni traws-gric yn gyntaf, yn symud y olwyn amser a'r dae adennill, yn gweithredu cyfnod o swyddfa cydweithredol; mae llwybr cyflym crich-singl yn mynd yn union i'r cyfnod nesaf pan fo ciaw lleol, tocyni ar gael neu ddeffryd cridd wedi'u gweithredu; dim ond pan fo'r tair yn wag y mae'n aros. Os oes taimr heb ei osod ac mae `has_dirty_reclaim()` yn gwir, pasio `None` at blocio anfeiddiant; yn gwrthdro, aros terfynol yn ôl terfyn amser olaf. Mae penderfyniad ciaw lleol wag yn darllen cyfrif hyd yn unig, heb sbarduno cylch parod. Cyfnod heb derfyn amser, heb groch adennill ac mae'r gweithredydd yn glên yn sipsynio darllen y cloc; mae'r darlleniad yn aros yn y safle lle cafodd ei symud o'r diwethaf; terfyni amser perthnasol a daleu cyfnodol wedi'u gosod yn ddiweddarach yn adnewyddu'r darlleniad gyda'r cloc yn gyntaf, yna datrys i amser absoliwt. Mewngofio o fewn ffrwd sydd wedi'i chyrodd gan ei hun yn adrodd gwall yn uniongyrchol.
- `poll_step`: symud ymlaen un gylch o'r budget lleol mewn ffordd rhwystrol, defnyddio `Duration::ZERO` ar gyfer cynulleidfa I/O yn gyfan gwbl heb rwystru'r gwresen galw, gan dychwelyd `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` i'r cylch digwyddiadau Rhyngwyneb Defnyddiwr gwedd i ofalu am y hollgofnodi nesaf.
- Mae'n gweithredu `Clock` a `LocalSpawn`; mae'r dadluniwr yn cau arwyddion, canslo tasgau, cyfuno threadiau gweithredu a rhyddhau'r gyrchwr mewn trefn sefydlog.

Mae `SystemClock` yn defnyddio `Instant` fel dechrau, darlleniad monotonig mewn nanos eiliw, gan gael system gysgu allan, ar gael yn unig o dan `std`. Ar metel craidd, pasia'r alwyr ei `Clock` ei hun drwy `with_clock`.

### Cyd-destun craidd a thasgau

Mae `CoreContext` yn dal cwdd barod, tabl tasgau gweithredol, olwyn amser, blwch mewn tocynnau gwasg craidd a phael blocio.

- `new`, `with_now_ns`: creu o sero neu o ddarlleniad penodedig.
- `enter`: mynediad i gyd-destun hyd nes cael ei dinistrio gan `CoreGuard`; `spawn` a `spawn_in` yn cynhyrchu tasg yn y grŵp rhagosodol neu grŵp benodol; `set_group_share` a `group_share` yn darllen a gosod cyfran grŵp.
- `drive_budget`, `drive_until_idle`, `drain_remote`: gweithredu cylch o fuddled cydweithredol, gweithredu tan bod yn wag, neu weithredu tocynnau gweddol ond.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: symud ymlaen a holi'r llinell amser; mae `next_deadline_ns` yn darllen storffydd a'i adlewyrchu wrth bob osod, tynnu a symud ymlaen, nid yw'r holi ei hun yn mwynhau'r olwyn amser.
- `next_slab_reclaim_ns`: y taran 1 Hz nesaf ar gyfer adfer slot tasg wag, yn dychwelyd yn unig pan fo bloc storfydd; os yw'r darlleniad wedi cyrraedd `u64::MAX`, yn dychwelyd `None` os yw gorgyrru ar ôl y taran nesaf.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; mae `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` o dan `std` yn unig.

Mae'r rhestr barod yn cael ei gyriogi gan `CoreContext::drive_budget` a `has_queued`; mae `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` a `clear` yn fanylion lluniadu mewnol y crate. Mae `drive_budget` yn dychwelyd `DriveStat { polled, has_more }`. Mae `COOP_BUDGET` yn gyllideb gydweithredol gyhoeddus; mae capasiti'r cylch, terfyn dilyniannau LIFO a siapiau sefydlog i gyd yn gysonion lluniadu mewnol y crate, heb eu henwi gan allanol.

- Mynediadau rhydd: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` yn gweithredu tasg a holi neu addasu pwysau grŵp ar gyfer y cyd-destun sydd eisoes wedi'i fewnoli.
- Gweithredu cydweithredol a rhagddybiaethu: mae `yield_now` yn dychwelyd `YieldNow` i roi'r hawl i eraill unwaith ac yn rhoi ailddrefnu i ben FIFO; mae `maybe_yield` yn dychwelyd `MaybeYield` ac yn rhoi'r hawl dim ond pan fydd y darn amser wedi'i dreulio; mae `need_preempt`, `preempt_slice_ns` a `set_preempt_slice_ns` yn darllen ac yn ffurfweddu darn amser cydweithredol pob craidd (rhagosol `DEFAULT_PREEMPT_SLICE_NS`).
- Grŵp dosbarthu pwysol: mae `SchedGroup` (gan gynnwys `DEFAULT`, `from_raw`, `as_u8` a `index`) yn nodi rhif y grŵp, gyda uchafswm o `MAX_SCHED_GROUP`, a phwysau rhagosol o `DEFAULT_SHARE`.
- Combinyddion heb neilltuo: mae `join`, `try_join`, `select` a `Either` yn arolygu'n gyfochrog neu'n rasio ar nifer sefydlog o weithrediadau ar stac y galwwr.
- Delweddau tasgau: mae `RawTask` yn darparu dosbarthu, canslo, ysgwyd a chysylltu ar lefel tasg; mae `TaskSched` yn gontract dosbarthu y mae'r dasg yn ei cario, mae `TaskHdr` yn ben tasg sefydlog o 56 baid, ac mae `current_owner_id` yn dychwelyd rhif perchennog y thread presennol.

Mae tasg cyfuno'n aros am `JoinHandle<T>` wedi'i threfnu i ben FIFO gan hysbysiad gororffoedd yn hytrach nag olwyn deffryd ddiweddaraf: tasgau o'r un lefel sydd wedi gorffen yn aml yn gorffen yn yr un cyfnod, rhedeg y cyfunwr yn gyntaf yn dim ond ei wneud yn blocio eto. Mae `JoinHandle<T>` yn gweithredu `Future<Output = ExecResult<T>>`; o dan `std` mae'r enw gwrthrych hwnnw'n `io::Result<T>`, ar metel craidd mae'n `hio_trait::IoResult<T>` heb adnodiad; darparu `is_finished`, `cancel`, `detach` ac `abort`. Mae `JoinResultExt` yn darparu `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel` ar y canlyniad, gan ganiatáu canslo a phanig gael eu gwahaniaethu.

### Amseru

Mae `TimerWheel` yn olwyn amser map bit pedair lefel; mae `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` yn cwmpasu gosod, diddymu, symud ymlaen a chwestiynu; mae `SLOT_CNT` a `WHEEL_SPAN` yn gysonion lluniadu mewnol y crate, mae `NS_PER_TICK` yn raddfa ddiofyn gyhoeddus, mae `NS_PER_TICK_NZ` yn ei ffurf `NonZeroU64` ar gyfer adeiladwyr graddfa; mae `tick_ns` a `span_ns` yn adrodd y graddfa amser rhedeg a'r hyd mwyaf y gellir ei gynrychioli. Mae `WHEEL_SPAN` bob amser yn cael ei gyfrif yn ôl y raddfa (2²⁴ pic), felly `span_ns = WHEEL_SPAN × tick_ns`: yn ddiofyn, mae 1 ms tua 4.7 awr, 250 µs tua 70 munud, a 125 µs tua 35 munud.

Mae `sleep` a `sleep_until` yn dychwelyd `Sleep` sy'n cynnwys `TimerNode` mewnol heb neilltuo cof; mae'r nod yn cael ei gychwyn yn lle ar yr arolygiad cyntaf, felly mae'r future mewnol eisoes yn barod, ac mae `Timeout` nad yw byth yn cael ei arolygu yn ysgrifennu disgrifiad amser terfyn yn unig heb adeiladu nod, mae `node` yn dychwelyd `None` cyn ei arolygiad cyntaf. Mae `timeout` a `timeout_at` yn dychwelyd `Timeout<F>`, gan adrodd `Elapsed` ar ormodiad; mae `interval` yn dychwelyd `Interval`, ac mae `tick` yn symud ymlaen yn ôl y cyfnod gan neilltuo cyflymiadau a gafodd eu gorwedd. Mae `Deadline` yn derbyn `Instant` (`std` yn unig) neu ddarllen nanosecondau. Mae `TimerSlot` yn slot timer ail-ddefnyddiol y gellir ei `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` a `poll_elapsed` droeon yn lle; os caiff ei ailosod i'r un amser terfyn, mae'n gweithrediad gwag.

Mae `now_ns`, `now_ms`, `try_now_ns` a `try_now_ms` yn darllen yr oriau monotonig y cyd-destun presennol; mae `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` a `try_set_wall_clock_us` (`std` yn unig) yn darllen ac yn ysgrifennu'r oriau wal Unix a gysonir yn ddigymell.

Mae `register_reclaim`, `try_register_reclaim` a `unregister_reclaim` yn rheoli'r croc adennill 1 Hz y cyd-destun, gyda chyfnod o `RECLAIM_INTERVAL_NS`; mae `TimerStat { fired, reclaimed }` yn adrodd nifer y nodau a ysgwydwyd ac nifer y crociau a weithredwyd mewn un cam ymlaen. Mae `ReclaimId` yn cofnodi'r cyd-destun perchennog a allwedd y slot â genhedlaeth, ac nid yw'n `Send`; mae `ReclaimSlot` yn rheoli cofrestriad a dad-gofrestriad idempotentaidd o fewn strwythur y gwesteiwr drwy RAII. Mae `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` a `WakeHookId` yn rheoli galwadau isel-gost a weithredir ar unwaith ar ôl i'r kernel ddychwelyd o rwystro.

`WeakReclaim<T>` yn cofrestru ar ôl ostwng `Rc<T>` i gyfeirnod gwan; ni fydd tiwt adfer yn ymestyn oes y perchennog: mae pob tiwt yn ceisio graddio i gyfeirnod cryf unwaith yn unig, pan mae'r perchennog wedi'i ryddhau mae'n weithlith wag, mae `is_alive` a `has_reclaim` yn dychwelyd `false`, ac mae'r cylch hew yn parcio yn hewlawn ar ei sail. Mae `new` yn gollwng amgylch y perchennog, ac mae `is_alive` yn gwirio bywyddeb yn uniongyrchol.

Ar ôl i'r oriau gyrraedd `u64::MAX`, nid oes yna adlen nesaf: mae holi amser terfyn yr adennill yn dychwelyd `None`, ac mae ysgogiadau hefyd yn cael eu trin fel heb amser terfyn; ni fydd y cylch yn troi'n wag heb ormodiad, ac ni fydd y crociau yn cael eu gweithredu droeon ym mhob cylch.

### Pael blocio

Mae'r cychwyn blocio cyfan dan nodwedd `std`. Mae `BlockingPool` yn creu y gwifren gweithiwr gyntaf ar y `spawn` cyntaf yn unig; gwifreni sydd anghynnil dros `idle_timeout` yn gorffwys eu hunain.

- `new(cfg)`, `with_wake(cfg, wake)`: creu'r poel yn ôl y cyfluniad; mae'r ffynhonnell arall yn dod gyda ffynhonnell dynnu'r cylch.
- `spawn`: cyflwyno cudw ac yn dychwelyd `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: gwylio cyfrifon neu cau'r pael.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: uchafswm rhagosol `DEFAULT_MAX_THREAD`, gwag rhagosol `DEFAULT_IDLE_TIMEOUT`; mae `WorkerInit` yn groc a weithredir unwaith gan bob thread gweithiwr cyn y dasg gyntaf, heb weithrediad yn y rhagosol, ac gall y platfform ei ddefnyddio i osod ymlyniad craiau effeithlonrwydd neu QoS gefndiriol.
- Mae `BlockingHandle` yn gweithredu `Future<Output = io::Result<R>>`, yn darparu `is_finished`, `cancel` ac `abort`; tynnu'r llawes yn canslo'r tasg.
- `spawn_blocking`, `try_spawn_blocking` a `worker_stack_byte`: yn cyflwyno cloi i'r cyd-destun presennol, neu'n cyfrifo gwaelod stac y thread gweithiwr (o leiaf 8 MiB, gan ymateb i `RUST_MIN_STACK`).

### Gwybo gwasg craidd a gwallau

- `WakeDrainQueue` a `WakeReturn`: mae `WakeDrainQueue` yn blwch derbyn tocynnau ar ochr y thread perchennog, ac mae `set_remote_wake` yn gosod ffynhonnell ysgydwu gylchol; mae `WakeReturn` yn ddelwedd cynhyrchydd a roddir i'r thread pell. Mae tocynnau traws-graidd yn disgyn yn uniongyrchol i bwyntiwr blwch derbyn y tasg, heb fynd trwy gofrestr na chloi; mae'r blwch derbyn yn cael ei ail-ddefnyddio fesul genhedlaeth, ac mae tocynnau sydd ddim yn cyd-fynd â'r genhedlaeth yn cael eu dychwelyd yn union i'r anfonwr; pan fydd y cyd-destun yn cael ei ddinistrio, maent yn dychwelyd i bwll ail-ddefnyddio o fewn y broses.
- `CoreState` a `TaskWakeRef`: mae `CoreState` yn amgáu rheoli ymylon cysgu traws-thread, ac yn allforio pedwar cysonyn cyflwr: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` a `CORE_PENDING`; mae `TaskWakeRef` yn ddelwedd ysgydwu uniongyrchol ddi-atomig o 8 baid, a grëir, ysgydwir a rhyddheir yn ddi-atomig ar y thread perchennog.
- `UiWakeBridge`: yn uno signalau ysgydwu traws-thread o amgylch `UiWakeAdapter` y platfform, gan ddarparu `new`, `adapter`, `is_armed` a `rearm_latch`.
- `BareCoreTlsSlot` a `register_bare_tls_hook`: ar gael dim ond o dan `not(feature = "std")`, i gyhoeddi slot statig pob craidd a chroc ar blatfformiau rhaw-batr.
- `ExecError`：gwahaniaethu rhwng canslo tasg, panig tasg, diffyg gweithredydd a gweithredydd wedi’i gau; o dan `std`, mae’n cael ei drawsnewid yn `std::io::Error`, ac ar benffordd nofrio mae’n cael ei drawsnewid yn `hio_trait::IoError`, gyda’r achos penodol wedi’i godio ym maes y cod system gwreiddiol, fel bod `JoinResultExt` yn dal i allu gwahaniaethu rhwng canslo a phanig. Mae `TaskWakeRef` yn cadw cyfeiriadur atomig 8 bait, ac mae `TaskHdr` yn cadw 56 bait; mae’r ddau wedi’u pennu gan `assert_size!` ar adeg cyfieithu.

## Manylion Arholiad Perfformiad

${ ./bench/detail.md }
