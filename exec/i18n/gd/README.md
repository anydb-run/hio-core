# hio_exec

Crèadh sgèith aon-chridh hio. Tha aon treid oiseag-taighe a' gabhail aon chrìd-chuir gu sònraichte; tha teirceanan, sreath-deiseil, cuileag-ama is lobhta-blocach uile air fìle air an treid sin, gun aon-dhiù air slèas teatach an sgèith, agus gun àireamhan atomach air an cur air bhog.

Bheir e trì rudan don t-sreath shuas: cruthachadh is dùsgadh ghnìomhan, dùsgadh ghnìomhan a rèir a' cheann-là, agus toirt ghairmean bacaidh do shnàithleanan taobh a-muigh a' chridhe. Thèid tachartasan crìochnachaidh a chur a-steach le draibhear an neach-gairm, mar sin faodaidh an aon kernel ruith air draibhear àrd-ùrlair fìor agus air cùl-taic deuchainn cinnteach cuimhne-a-mhàin.

## Deuchainn Coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Cunntadh iomraidh claonta: tha ceann gnìomha 56 beite a' cleachdadh cunntadh àbhaisteach air snàithlean an t-sealbhadair; chan eil ach dùisgeadair a chaidh a chlònadh thar-cheann a' gabhail a' chunntais chèin; tha dùsgadh, clònadh agus leigeil saor ionadail uile nan leughaidhean/scrìobhaidhean àbhaisteach.
- Slat-teircean pàig: tha clàran-meadhan 128 gu 2048 bheata (còig ìre) a' gearradh blocan bho shlabhraidhean 16 KiB le aonaranachd 16 bheata; tha gach cridh a' cumail càchais blocaan saor, gun àireamhan atomach air slèas teatach cruthachaidh is crìochnachaidh, is seòladh seasmhach fad beatha an teircein; nuair a thèid gach bloca slabhraidh a thilleadh, thèid an slabhraidh a chur air ais gu dìreach don roinnear iomlan, is thèid càchais clàran nach eil air an cleachdadh airson aon cheann-latha 1 Hz a sguabadh air ais don shlabhraidh, gus nach eil cridhean saor a' cumail cuimhne airson ùine fhada. Tha fuirich aig a bheil feum air aonaranachd os cionn 16 bheata a' tilleadh gu roinn sluaigh neo-eisimeileach.
- Cur-à-bhog freumh gun atom: tha an cur-à-bhog aig freumh `block_on` a' cumail àireamh-athair is bit cur-à-bhog ann am bunaidhean cumanta an treid-innle; chan eil cur-à-bhog ionadail, clòin is leasaich a' cur air bhog àireamhan atomach; chan eil ach cur-à-bhog air a chluanach gu treid eile a' dol am meud gu athair làidir is a' cur fios thar raon atomach don loop. Tha cur-à-bhog thar chrìdhean air a chur a-mach tro slat-hook gun aon-dhiù, gun aon-dhiù airson gach cur-à-bhog; aig comharra dùnaidh, feitheir leis na comharran thar-crìdhe a tha air an slèas a dhèighinn, an uair sin thionndaidhidh na h-atharr ionadail a tha air fhàgail gu àireamh-atharr làirich, is thèid cur-à-bhog an-àm a chruinneachadh leis an treid mu dheireadh a thèid a leasachadh.
- Aon-thiodhail a-steach don loop: chan eil an t-uirmeair ach aon thiodhail co-theacsa gach cearcall; tha bileagan cur-à-bhog, aiseag-ama is dràibh teirceanan a' toirt a-steach an aon staid-tiodhail; cearcall gun tomhais-ama a' seòladh gu mall an uaireadair aig gach 64 cearcall, agus loop saor no ionadail-gu-lèir nach eil a' cur an uaireadair an obair gach cearball tuilleadh.
- Snùith-fhilleach air a stiùradh le cur-à-bhog farsaing: chan eil buidseit-stail air ath-shuidheachadh gu `SHORT_SPIN_CNT` ach nuair a thill bileag thar chrìdhean dha-rìribh, no nuair a chì an t-uirmeair cur-à-bhog farsaing; gach uair snùith nach fhaigh obair, thèid a leasachadh. Mar sin, tha loop I/O aon-chridh gun snùith ro dhorchadas cridhe, agus nuair a bhios pròisealaiche farsaing a' briseadh, ghabhaidh e an cur-à-bhog a leanas.
- Teirceanan gun athair: tha teirceanan air an cruthachadh tro cho-theacsa cridhe a' clàradh àireamh co-theacsa, comharra bònca is ginealach a-mhàin, aon àireamh-athair nas lugha air gach cruthachadh is leasachadh; tha bileagan thar chrìdhean a' tighinn gu dìreach don bhònca sin, gun sgrùdadh air clàraich iomlan. Tha bònca air ath-cleachdadh a rèir ginealaich, agus tha bileagan fhillte air an cur air ais don neach-taigheadair, gus nach sgrìobh cur-à-bhog an-àm ann an co-theacsa ùr.
- Ciudha deiseil gun riarachadh: tha fàinne stèidhichte 2 KB a' fuireach gu maireannach ann an cache L1, a bharrachd air sloc an dùisgidh as ùire agus liosta-cheangail thar-shruth ionnsaigheach a bhios ag ath-chleachdadh raointean ceinn gnìomha; às dèidh don mhullach-thuile traogh, tillidh a' chiudha chun an àite stèidhichte.
- Tiogairmeachd ùine-chunbhalach: tha cuibhle-ùine bhìteaigeach ceithir-ìre le 64 shloc a’ gabhail suas 4 KB san iomlan; thèid an ath-ùine-crìochnachaidh obrachadh a-mach aon turas le rothlachadh a’ bhìteaige agus cunntadh nan neoni aig an deireadh, agus thèid a h-uile shloc falamh a leigeil seachad; tha `TimerSlot` fa leth rim faighinn cuideachd, a ghabhas ath-luchdachadh san àite agus a chur às. Faodaidh `with_tick_ns` an sgèile atharrachadh gu 250 µs no 500 µs; fuirichidh cruth na ceithir-ìre, 64-shloc agus an cleachdadh 4 KB mar an ceudna, ach ghearrar an ùine as fhaide a ghabhas riochdachadh le làn chuairt a rèir na sgèile ùire. Bidh ùine-crìochnachaidh fo-sgèile a’ cleachdadh slighe luath nan nanodiogan mionaideach; mura ruig an ùine crìochnachaidh, cumaidh e an liosta-cheangail gun atharrachadh, agus nuair a thèid e thar ìrean, thèid an liosta iomlan de phuingean-crìochnachaidh a sgaoileadh a-rithist ann am buidheann, le FIFO air fhàgail taobh a-staigh an aon shloc. Nuair a thèid iad a chur às ann am buidheann, thèid ath-chunntadh aon turas a dhèanamh dìreach às dèidh a’ phuing as lugha làithreach a thoirt air falbh, gus sgrùdadh fa leth a gach fear a sheachnadh.
- Uaireadair-balla leisg agus easgan às dèidh dùsgaidh: leughaidh `now_ns` / `now_ms` an t-uaireadair monotonach a chaidh a thasgadh leis an eagrachadair gach cuairt; cleachdaidh `wall_clock_us` / `wall_clock_ms` co-chothromachadh leisg gus gairmean-siostaim `clock_gettime` tricead-àrd a sheachnadh; leigidh `register_wake_hook` le cothlamadh-phuingean no inneal-staid easgan ìosal-chosgais a chlàradh a rèir ginealaich airson an dèidh tilleadh bho dhùsgadh an einnsein.
- Sgiobachadh buidhnean cuideamach: taghaidh am buidheann-sgiobachaidh cuideachaidh a rèir an ùine-obrachais bhirtuail as ìsle às dèidh sgrìobadh; thèid sgaoileadh nan cothrom a thionndadh gu inbhich ro-àireamhaichte, agus chan eil feum air ach iomadachadh-leasachadh aon turas agus gluasad-deas aon turas airson cunntadh, gun roinn iomlanachd shlàn-àireamhach tuilleadh; thèid cunntadh a dhèanamh gach turas-poll a rèir an eadar-dhealachaidh anns an t-uaireadair-balla, agus chan eil cunntadh aon turas nas àirde na sliseag cho-obrachail; cha tèid ùine far a bheil an t-siostam-obrachaidh air an snàithlean a’ chridhe a snàgadh a chunntadh sa bhuidheann a chaidh a snàgadh; fiù ’s ma bhios blocadh fìor taobh a-staigh poll, chan eil ach aon sliseag air a chunntadh, oir tha e mu thràth a’ gabhail an chridhe gu lèir, agus bu chòir a’ ghnìomh bhlocaichte a bhith air a chur dhan phuing-bhlocaidh; leigeadh cridhe nach do chleachd am buidheann cuideachaidh a-riamh seachad air ath-shuidheachadh falamh gu tur.
- Cruinneachadh cuimhne saor: tha croch-cruinneachaidh 1 Hz a' gluasad leis an loop, agus faodaidh clàr-slata, lobhta-buffair no dràibhear a chleachdadh gus cuimhne-fiosaigeach saor a thilleadh, gun teircean-mìnid sònraichte; tha crocha air a stòradh ann an clàr-slata dlùth le ginealach, tha chlàraich is sgrùdadh-beò ann an ùine-chàra, agus tha dealbh-cheann-latha a' cleachdadh an aon bhuffair, gun roinn aig obair seasmhach; tha clàran-meadhan saor aig clàr-slata teircean cuirmichte air an ceann-latha seo cuideachd, agus chan eil ach nuair a tha blocaan càchais ann a chur an ath àireamh-cruinneachaidh ann an cuìg-beaga stail.
- Lobhta-blocach tòiseachaidh-mall: chan eil ach an teircean-blocach ciad a' cruthachadh treid-obrach, agus nuair a ruitheas ùine-fhillte saor, thèid an treid a falbh gu tur; chan eil treidean air fàgail air cridhean nach eil air lobhta-blocach a chleachdadh; thèid toradh a thilleadh tro shlèas aon-mhùthach gun aon-dhiù, gun aon-dhiù aig seòladh feitheir, agus thèid sguir agus dùnadh lobhta a thionndadh gu mearachd shònraichte.
- Dùnadh ann an òrdugh: bidh an neach-gnìomhachaidh a' dùnadh na freumh-dhùisg an toiseach, an uair sin a' cur air cùl ghnìomhan gnìomhach, a' glanadh na cuibhle-nì, a' tighinn còmhla ris na snàithlean-obrach, agus mu dheireadh a' leigeil an draibhear saor; cha bhuail dùsgadh fadalach ach comharra a tha dùinte mar-thà.
- `no_std` + `alloc` dà-shlighe: tha an feart stannardach `std` a' toirt seachad uaireadair siostam, lobhta treid-blocach is tionndadh mearachdan leabharlann stannardach; nuair a dh'fhaidheas feartan stannardach, thèid crèadh sgèith, cuileag-ama is bònca bileagan a thomhas gu tur, agus thèid staid ionadail a chumail le eadar-aghaidh slat-aonaidh, faodaidh foirmealachd nò-gan-bhùth `register_bare_tls_hook` a chleachdadh gus "àireamh cridhe an-dràsta + comharra slat gach cridh" a chlàradh, is a tilleadh gu slat stèidhichte staitigeach cridh 0 nuair nach eil ann.

## Cruth nam faidhle

- `src/lib.rs`: ro-shealladh aig ìre a’ phacaid agus às-tharraing nan eadar-aghaidhean poblach.
- `src/task/`: ceannan ghnìomhan, cunntadh-iomraidh le claonadh, innealan-staid agus làimhsealaichean gnìomh thùsail.
- `src/slab.rs`: tasgaidhean shlocan ghnìomhan a rèir seòrsa-meud air gach cridhe, gearradh 16 KiB gach duilleag agus ath-chuairteachadh aig ìre duilleige.
- `src/tls.rs`: shlocan aon-ghnèitheach airson staid gach cridhe, staid ionadail shnàithleanan an host agus easgan shlocan gun host.
- `src/cold_mutex.rs`: eadar-theachd-shlànachaidh airson slighean fuara: `Mutex` an host no glas-spìn aon-bhaidse gun host.
- `src/portable.rs`: co-aonadh ann an suidheachadh panac, crìochnachadh air sgàth thar-sgaoilidh cunntaidh-iomraidh agus tilleadh le leigeil-seachad.
- `src/waker.rs`: clàran dùsgaidh dà-shligheach, dùsgadairean air iasad agus bogsaichean-pòsta ticheadh thar chridheachan.
- `src/queue/`: cuairt nan gnìomhan deiseil, liostaichean-sgaoilidh, buidseat co-obrachail agus co-theacsa gach cridhe.
- `src/sched/`: co-obrachadh roinn-ama, toirt thairis èiginneach agus sreathan cothromach cuibheasach (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: cuibhle-ama, bunaitean cadail is cunntas-ùine, tiomaint chuibhreannach, `TimerSlot` a ghabhas ath-luchdachadh san àite, cràbhach ath-ghlacadh 1 Hz (`ReclaimSlot`) agus cràbhach às dèidh dùsgaidh.
- `src/blocking.rs`: puing shnàithleanan blocaichte a thèid a chruthachadh a rèir feum agus a leigeil às nuair a bhios e falamh (`std` a-mhàin).
- `src/blocking_job.rs`: aonad dì-cheadachaidh seòrsa airson gnìomhan blocachaidh, slota aon-fhàilte airson toraidhean agus `BlockingHandle` (`std` a-mhàin).
- `src/stack.rs`: àireamhachadh ìre-ìosal stack nan snàithleanan-obrach (`worker_stack_byte`, `std` a-mhàin).
- `src/exec/`: cearcall an eagrachair, uaireadair an t-siostaim agus òrdugh dùnaidh.
- `src/step.rs`: drochaid gun bhlocadh airson stiùireadh aon-cheum a rèir cuairt-thachartasan an host (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` le geata smachd-oir airson trì staid-cadail agus `TaskWakeRef`, làimhseach dùsgaidh dìreach gun atamachd.
- `src/ui_wake.rs`: `UiWakeBridge`, drochaid dùsgaidh UI an host a chuireas oirean thar shnàithleanan còmhla.
- `src/join.rs`: làimhsealaichean ceangail ghnìomhan agus leudachadh toraidh.
- `src/comb.rs`: `join`, `try_join`, `select` agus `Either` gun taigheadas ùr.
- `src/error.rs`: adhbharan fàilligeadh ghnìomhan.
- `examples/exec_loop.rs`: taisbeanadh iomlan: ghnìomhan às-mhalairteach, leigeil-seachad, tiogairmeachdan, blocadh agus glanadh aig dùnadh.

## Cleachdadh agus eadar-aghaidh

```rust
//! ! Driog `Executor` air cùl-raon mock deatanna: teircean air an cur air bhog,
//! ! fàg co-oibrich, feithe air sleep, interval is timeout, cuir a-mach
//! ! dòigh-dhùnaidh blocach, ceangail croch-cruinneachaidh 1 Hz, is taisbean
//! ! gu bheil teircean cùl-raon air an sguir nuair a sgaras an uirmeair.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Àireamh cheann-latha cruinneachaidh a chaidh a fhaicinn.
struct TickHook {
  /// Àireamh nan ceann-latha a chaidh a fhaicinn.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Suidich flaga nuair a thèid an future a chumail a thoirt air falbh.
struct DropProbe {
  /// Flag air a roinn leis an treid mhuin.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Luach air a chruinneachadh airson taisbeanadh.
struct Summary {
  /// Toradh teircean air a chur air bhog, air a leughadh tro `JoinResultExt`.
  joined: u32,
  /// Toradh teircean air a chur air bhog tro sheòrsaichean sgeulachd.
  nested: u32,
  /// Toradh dòigh-dhùnaidh blocach air a chur air bhog.
  offloaded: u32,
  /// Àireamh cheann-latha cruinneachaidh a chaidh a fhaicinn fhad 'sa bha an future freumh a' codladh.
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
    // Tha an teircean air a chur air bhog a' fàgadh trì tursan mus tèid luach a ghintinn.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Tha seòrsaichean sgeulachd a' comharrachadh co-theacsa far a bheil an treid a' tighinn a-steach.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Tha an dòigh-dhùnaidh blocach a' ruith a-muigh an chrìdhe, is a' cur toradh air ais tro loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Aon cheann-latha gach cearcall, air a sholair leis an aon chùileag-ama 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Tha a' chodladh a-staigh os cionn an ùine-chuir, mar sin ruitheas am farpais roimhpe.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tha an teircean air a sguir ag aithris sguir seach a' luach a thilleadh.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Às deidh don uaireadair-tomhas cearcall a ruighinn, thèid an croch 1 Hz a chur an gnìomh.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tha an teircean cùl-raon a' stèidheachadh an seo; nuair a thèid an uirmeair a thoirt air falbh, thèid a sguir.
    // Chaidh am pròin a ghrabhadh leis an future, mar sin bidh teirceanan nach eil air seòladh fhathast a' toirt air falbh e.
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

Tha an taisbeanadh slàn ri fhaicinn ann an `examples/exec_loop.rs`, agus e a' ruith air cùl-taic deuchainn cinnteach.

## Eadar-aghaidh

### An neach-gnìomhachaidh

Tha `Executor<D, C = SystemClock>` fo `std` mar bhunaiteach ceangailte ri clòk an t-siostaim, a' cur cùl-raon aon chridhe còmhla ri dràibhear; air inneal gun chòd-obrachaidh (`not(feature = "std")`), chan eil clòk an t-siostaim ann, agus mar sin feumar seòrsa na clòige a thoirt seachad gu follaiseach ann an `Executor<D, C>`. Tha an aon chur-iomlan ioma-ghnèitheach a' taicd an dà thogail, agus chan eil an t-òrdugh cuairteachaidh is dùnaidh air a sgrìobhadh ach aon turas.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: togail le clòk an t-siostaim (mar bhunaiteach no le ìre-ghleusaidh shònraichte), le clòk an dràibh fhèin, no le clòk sam bith; chan eil `new` agus `with_tick_ns` rim faighinn ach fo `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: faigh an dràibhear, cùl-raon a' chridhe, làimhseach dùsgaidh na cuairte, tèid a-steach don chùl-raon, no faigh geata smachd-oir cadail `CoreState` a' chridhe seo.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: cruthaich gnìomhan anns a' bhuidheann bhunaiteach no ann an `SchedGroup` shònraichte, agus socraich no leugh co-roinn na buidhne-sgiobachaidh.
- `spawn_blocking`, `set_blocking_cfg`: cuir dùmhail blocachaidh a-steach agus socraich a' chumhachadh aige mus tèid am pùl a chruthachadh; chan eil ach an dà fheidhm seo rim faighinn fo `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: stàlaich no leugh buidseat sgrùdaidh; tha `PollBudget` air a roinn eadar buidseat gnìomhan co-obrachail agus buidseat sgrùdaidh trang ann an staid an neach-cleachdaidh. Tha `from_mode` a' mapadh `PollMode::BusyPoll` gu uinneag snìomhaidh nach eil nas motha na `MAX_BUSY_POLL_US` (50 µs), agus cumaidh e buidseat gearraidh airson nam modalan feitheamh eile; tha `set_backoff_from_profile` a' sgrìobhadh doimhneachd snìomhaidh is leigeil às an dealbh-hardware a-steach don chumhachadh leig-seachaidh coitcheann.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: cuir no thoir air falbh cràbhach ath-ghlacadh 1 Hz, no dùsgadh a thèid a ghairm às dèidh tilleadh bho fhreastal blocachaidh.
- `set_ui_wake`, `clear_ui_wake`: stàlaich no dì-stàlaich `UiWakeBridge`, a' cur tachartasan cuairt-thachartasan UI an host còmhla nuair a thèid dùsgadh bho chianal, agus ag ath-luchdachadh glacadair na h-oire gu fèin-obrachail aig toiseach gach `poll_step`.
- `block_on`: dràibh an future freumh. Gach cearcall, thèid bileagan thar-crìdhe a ghlanadh an toiseach, aiseag a' chùileag-ama is cheann-latha cruinneachaidh, is aon chuar buidseit co-oibrich a chur an gnìomh; air slèas luath aon-chridh, nuair a tha obair fhathast anns an sreath ionadail, bileagan ri phròiseas, no cur-à-bhog freumh, thèid a-steach don ath chearball gu dìreach, agus chan eil ach nuair a tha na trì uile falamh a bhios feitheamh. Gun tomhais-ama is `has_dirty_reclaim()` an dràibh a' faighneachd "chan eil," cuir `None` gus blocaich gun chrìch, seach sin feitheamh cuibhneach aig an ùine-chuir as ìsle. Tha dearbhadh sreath ionadail falamh a' leughadh àireamh-adhair a-mhàin, gun sgrùdadh air an cearcall-deiseil. Cearball far nach eil ùine-chuir, gun chroch-cruinneachaidh, is gun eileamaidh an dràibh, thèid an leughadh uaireadair a leum thar, is thèid an leugh a chumail aig àite an aiseag mu dheireadh; bidh ùinean-chuir buntainneach is cheann-latha cearclach air an ceangal às deidh sin a' leughadh an uaireadair an toiseach gus an leugh a shìolachadh, an uair sin a chur an cèill mar ùine-chùil. Thèid mearachd gu tur nuair a thèid re-imearsa taobh a-staigh future air a dràibheadh fhèin.
- `poll_step`: brosnach aon chuairt den bhuidseat ionadail gun bhlocadh; airson I/O, cleachd `Duration::ZERO` gu teann gun an snàithlean gairm a bhacadh. Thoir air ais `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` gus an urrainn do chuairt-thachartasan UI an host an ath-sgiobachadh a chur air dòigh.
- A' cur `Clock` agus `LocalSpawn` an gnìomh; bidh an sgriosadair a' dùnadh nan comharran, a' cur air cùl nan gnìomhan, a' tighinn còmhla ris na snàithlean-obrach agus a' leigeil an draibhear saor ann an òrdugh stèidhichte.

Tha `SystemClock` a' cleachdadh `Instant` mar phoinnte-tùs, le leugh nanosecond aon-eagrach, gun ùine dhormaidh siostam, fo `std` a-mhàin. Air nò-gan-bhùth, thèid don neach-gairm `Clock` fhèin a chur tro `with_clock`.

### Co-theacsa ceinn agus gnìomhan

Tha `CoreContext` a' cumail a' chiudha deiseil, clàr nan gnìomhan gnìomhach, a' chuibhle-nì, bogsa a-steach tiogaidean thar-cheann agus an linne bacaidh.

- `new`, `with_now_ns`: a' cruthachadh bho neoni no bho leughadh a chaidh a thoirt seachad.
- `enter`: tèid a-steach don chùl-raon gus an tèid `CoreGuard` a sgrios; cruthaicheas `spawn` agus `spawn_in` gnìomhan anns a' bhuidheann bhunaiteach no ann am buidheann shònraichte; leughaidh no socrachaidh `set_group_share` agus `group_share` co-roinn na buidhne.
- `drive_budget`, `drive_until_idle`, `drain_remote`: a' cur a-mach aon bhuidseat cho-obrachail, a' ruith gus am bi e fionn, no a' làimhseachadh tiogaidean cèin a-mhàin.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: brosnach agus ceasnachadh loidhne-ama; leughaidh `next_deadline_ns` an stòras-cach a thèid ùrachadh gach turas a thèid eadar-cheangal, dì-cheangal no brosnachadh, agus chan eil an ceasnachadh fhèin a' gabhail cuibhreann den chuibhle-ama.
- `next_slab_reclaim_ns`: an ath bheat 1 Hz airson ath-ghlacadh slotaichean gnìomhan fhalamh; chan eil e a' tilleadh ach nuair a tha blocan stòrais-cach ann. Ma tha an luach air ruighinn `u64::MAX` agus ma bhiodh a bharrachd beat a' dol thairis air, tilleadh `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; chan eil `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt` no `has_blocking_pool` rim faighinn ach fo `std`.

Tha an sgioba deiseil air a stiùireadh le `CoreContext::drive_budget` agus `has_queued`; tha `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` agus `clear` nam mion-fhiosrachadh structair taobh a-staigh a’ crate. Tha `drive_budget` a’ tilleadh `DriveStat { polled, has_more }`. Tha `COOP_BUDGET` na bhuidseat co-obrachail poblach; chan eil comas na cuairte, crìoch nan leughaidhean LIFO an dèidh a chèile no na cruthan stèidhichte air an ainmeachadh a-muigh, ach ’s e cunbhalan structair taobh a-staigh a’ crate a th’ annta.

- Prìomh phuingean-freastail: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share` agus `try_group_share` airson gnìomhan a sgaoileadh a rèir a' chùl-raoin anns a bheil sinn air tighinn a-steach, agus cuideam na buidhne a cheasnachadh no a ghluasad.
- Leigeil ma sgaoil agus gabhail thairis le co-obrachadh: tha `yield_now` a’ tilleadh `YieldNow` gus smachd a leigeil aon turas agus an ath-rèiteachadh fhàgail aig an taobh FIFO; tha `maybe_yield` a’ tilleadh `MaybeYield` agus cha leig e smachd ach nuair a thèid an t-earrann-ama aig a’ cheann; tha `need_preempt`, `preempt_slice_ns` agus `set_preempt_slice_ns` a’ leughadh agus a’ rèiteachadh earrann-ama co-obrachaidh gach cridhe (bho thùs `DEFAULT_PREEMPT_SLICE_NS`).
- Buidhnean rèiteachaidh cuibheasach: tha `SchedGroup` (a’ gabhail a-steach `DEFAULT`, `from_raw`, `as_u8` agus `index`) a’ comharrachadh àireamh a’ bhuidhinn, le uachdar `MAX_SCHED_GROUP` agus cuibheas bhunaiteach `DEFAULT_SHARE`.
- Co-churraichean gun sgaoileadh: tha `join`, `try_join`, `select` agus `Either` a’ dèanamh co-shìnteachd le àireamh stèidhichte de phàirtean air stac an gairmiche, tro pholladh no rèis.
- Làimhsealaichean ghnìomhan: tha `RawTask` a’ toirt seachad rèiteachadh, cur-dhìoch, dùsgadh agus ceangal aig ìre ghnìomh; tha `TaskSched` na chùmhnant rèiteachaidh a bheir ghnìomh leis fhèin, is `TaskHdr` na cheann ghnìomh stèidhichte 56 bait, agus tha `current_owner_id` a’ tilleadh àireamh-seilbhe an t-snàithlain làithreach.

Tha teircean tagh a bhios a' feitheamh air `JoinHandle<T>` air an cuairteachadh air an deagh-fheadhainn FIFO le fios crìochnachaidh seach slat cur-à-bhog mu dheireadh: gu tric bidh teirceanan co-ìre a chaidh a chrìochnachadh a' crìochnachadh sa chearball a tha sin, is bidh a' ruith an t-saighdeir an toiseach a' blocaich a-rithist air a dh'fhaighinn. Tha `JoinHandle<T>` a' cur `Future<Output = ExecResult<T>>` an gnìomh, fo `std` is e `io::Result<T>` an t-ainm-eile, is fo nò-gan-bhùth is e `hio_trait::IoResult<T>` gun roinn; tha `is_finished`, `cancel`, `detach` is `abort` air an solair. Tha `JoinResultExt` a' toirt `exec_error`, `is_cancelled`, `is_panicked` is `unwrap_or_cancel` air toradh, gus am faigh sguir is uasal eadar-dhealachadh.

### Ùineachadh

Tha `TimerWheel` na chuibhle-ùine bhìteaigeach ceithir-ìre; còmhdhaichidh `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` agus `next_deadline_ns` ceangal, cur às, adhartachadh agus ceasnachadh; tha `SLOT_CNT` agus `WHEEL_SPAN` nan cunbhalan structair taobh a-staigh a’ crate, agus tha `NS_PER_TICK` na sgèile bhunaiteach phoblach, agus `NS_PER_TICK_NZ` na sheòrsa `NonZeroU64` aice airson togairlichean sgèile; tha `tick_ns` agus `span_ns` a’ cur fios air sgèile obrachaidh agus an ùine as fhaide a ghabhas riochdachadh. Tha `WHEEL_SPAN` an-còmhnaidh air a chunntadh a rèir sgèile (2²⁴ ìrean), agus mar sin `span_ns = WHEEL_SPAN × tick_ns`: leis an roghainn bhunaiteach 1 ms, mu 4.7 uair a thìde; aig 250 µs, mu 70 mionaid; agus aig 125 µs, mu 35 mionaid.

Tha `sleep` agus `sleep_until` a’ tilleadh `Sleep` le `TimerNode` am broinn, gun chuimhne a sgaoileadh; thèid an nòd a thoirt gu buil air an àite aig a’ chiad pholladh, agus mar sin, ma tha am future a-staigh deiseil mu thràth, chan eil `Timeout` nach eil a’ polladh a-riamh ach a’ sgrìobhadh mìneachadh na h-ùine-crìochnachaidh gun a bhith a’ togail nòd, agus tha `node` a’ tilleadh `None` mus tèid a pholladh a’ chiad uair. Tha `timeout` agus `timeout_at` a’ tilleadh `Timeout<F>` agus a’ cur an cèill `Elapsed` nuair a thèid an t-ùine seachad; tha `interval` a’ tilleadh `Interval`, agus tha `tick` a’ gluasad air adhart a rèir a’ chuairt agus a’ leigeil seachad beatan a chruinnich. Gabhaidh `Deadline` `Instant` (gu `std` a-mhàin) no leughadh nan nanodiogan. Tha `TimerSlot` na shloc tiomair ath-chleachdte a ghabhas `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` agus `poll_elapsed` a dhèanamh air an àith; ma thèid a chur air ais chun an aon àm-crìochnachaidh, chan eil e ag obair idir.

Tha `now_ns`, `now_ms`, `try_now_ns` agus `try_now_ms` a’ leughadh cloc monotonach a’ cho-theacsa san eileamaid; tha `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` agus `try_set_wall_clock_us` (gu `std` a-mhàin) a’ leughadh agus a’ sgrìobhadh cloc-balla Unix a chaidh a cho-chothromachadh gu faoileach.

Tha `register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` a’ dèiligeadh ri easgan ath-ghlacadh 1 Hz aig a’ cho-theacsa san eileamaid, le cuairt `RECLAIM_INTERVAL_NS`; tha `TimerStat { fired, reclaimed }` a’ cur an cèill àireamh nan nòdan a chaidh a ghnìomhachadh agus nan easgan a chaidh a ruith ann an aon adhartas. Tha `ReclaimId` a’ clàradh a’ cho-theacsa-seilbhe agus iuchair an t-sloc le ginealach, agus chan eil e `!Send`; tha `ReclaimSlot` a’ dèiligeadh ri clàradh idempotent agus dì-chlàradh nuair a thèid a sgrios taobh a-staigh an structair-host tro RAII. Tha `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` agus `WakeHookId` a’ dèiligeadh ri gairmean-tionnsgain ìosal-choise a thèid a ruith sa bhad às dèidh don chridhe tilleadh bho bhacadh.

Bidh `WeakReclaim<T>` a' leasachadh `Rc<T>` gu iuchair lagh an uairsin a' clàradh; cha dhèan buid a' ghillidh beatha an seilbhiche fada: air gach buid, chan eile i a' feuchainn a leasachadh ach aon uair, nuair a tha an seilbhiche air a chur à seachd bidh i na ghnìomh gun aomach, `is_alive` agus `has_reclaim` a' cur air ais `false` a-mach, bidh an luibh fhalamh a' seasamh gun chrìoch stèidh air an sin. Bidh `new` a' pacadh an seilbhiche, bidh `is_alive` a' sealltainn an beatha gu dìreach.

An dèidh don chloc ruighinn `u64::MAX`, chan eil an ath-bheatan ann: cha till ceist air àm-crìochnachaidh ath-ghlacadh ach `None`, agus thèid gnìomhachadh a làimhseachadh mar gun àm-crìochnachaidh; cha tèid a’ chuairt a chur air bhog gu falamh, agus cha tèid na h-easgan a ruith a-rithist gach cuairt.

### Linne bacaidh

Tha an lobhta-blocach gu lèir fon feart `std`. Chan eil `BlockingPool` a' cruthachadh a' chiad treid-obrach ach aig ciad `spawn`, is thèid treid a falbh gu tur nuair a ruitheas `idle_timeout`.

- `new(cfg)`, `with_wake(cfg, wake)`: a' cruthachadh linn a rèir a' chumraich, bidh an dàrna cuid a' toirt goirèid aghaidh na luibhe.
- `spawn`: a' cur a-steach dùnadh agus a' tilleadh `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: a' coimhead air cunntasan no a' dùnadh na linne.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ’s e `DEFAULT_MAX_THREAD` an t-uachdar bhunaiteach agus `DEFAULT_IDLE_TIMEOUT` an t-àm fuasgail bhunaiteach; ’s e `WorkerInit` easgan a thèid a ruith aon turas ro a’ chiad ghnìomh aig gach snàithlean-obrach, gun dad a dhèanamh bhon tùs, agus faodaidh an àrd-ùrlar e a chleachdadh gus ceangal ri cridheachan èifeachdas-lùtha no QoS cùl-raoin a shuidheachadh.
- Tha `BlockingHandle` a' cur `Future<Output = io::Result<R>>` an gnìomh, a' toirt seachad `is_finished`, `cancel` agus `abort`; ma thèid an làmh a thilgeil air falbh, thèid an gnìomh a chur air cùl sa bhad.
- `spawn_blocking`, `try_spawn_blocking` agus `worker_stack_byte`: cuiridh iad dùmhail a-steach don cho-theacsa san eileamaid, no nì iad àireamhachadh ìre ìosal stac nan snàithleanan-obrach (co-dhiù 8 MiB, a’ freagairt ri `RUST_MIN_STACK`).

### Dùsgadh thar-cheann agus mearachdan

- `WakeDrainQueue` agus `WakeReturn`: tha `WakeDrainQueue` na bhogsa-taice air taobh an t-snàithlein-seilbhe, agus tha `set_remote_wake` a’ stàladh tùs dùsgaidh chuairteach; tha `WakeReturn` na làimhsealaiche riochdaire a thèid a chur ri chèid dhan t-snàithlean iomallach. Thèid ticheadan eadar-chridheach a chur dìreach gu comharra bogsa-taice a’ ghnìomh, gun reicistear agus gun ghlas; ath-chleachdar am bogsa-taice gach ginealach, agus thèid ticheadan le ginealach mearachdach a chur air ais don neach-cuiridh mar a tha iad; nuair a thèid an co-theacsa a sgrios, thèid iad air ais don stoc ath-chleachdaidh taobh a-staigh a’ phròiseis.
- `CoreState` agus `TaskWakeRef`: tha `CoreState` a’ cuimseachadh geata smachd air iomlaid fàbhar-dùisg eadar-shnàithleach agus a’ toirt a-mach na ceithir chunbhalan staid `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` agus `CORE_PENDING`; tha `TaskWakeRef` na làimhsealaiche dùsgaidh dhìreach, 8 bait, gun atomachd, a thèid a thogail, a dhùsgadh agus a leigeil ma sgaoil aig an taobh-seilbhe gun atomachd idir.
- `UiWakeBridge`: tha e a’ co-aonadh comharran dùsgaidh eadar-shnàithleach timcheall air `UiWakeAdapter` an àrd-ùrlair, agus a’ toirt seachad `new`, `adapter`, `is_armed` agus `rearm_latch`.
- `BareCoreTlsSlot` agus `register_bare_tls_hook`: chan eil iad air an cur ri fhaighinn ach fo `not(feature = "std")`, airson slocan stèidhichte gach cridhe agus easganan a chur air bhog air àrd-ùrlaran gun OS.
- `ExecError`：aithnich eadar toirt air ais ghnìomh, clisgeadh ghnìomh, easbhaidh eagrachaidh agus eagrachadh dùinte; fo `std`, tionndaidh gu `std::io::Error`, agus fo inneal-bhog lom, tionndaidh gu `hio_trait::IoError`, leis an adhbhar sònraichte air a chòdachadh ann am farsaingeachd a’ chòd siostaim thùsail, agus mar sin faodaidh `JoinResultExt` fhathast toirt air ais agus clisgeadh aithneachadh. Cumaidh `TaskWakeRef` làimhseachadh neoni 8 bhait a tha co-aoiseach, agus cumaidh `TaskHdr` 56 bhait; tha an dà chuid air a shocrachadh le `assert_size!` aig àm compaileachaidh.

## Mion-sgiobachadh an Deuchainn Coileanaidh

${ ./bench/detail.md }
