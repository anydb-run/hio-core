# hio_exec

Carnál sceideal inearraigh amháin do hio. Inearraí amháin an Córais Oibriúchta a bhaineann úsáid as carn ghníomhaithe amháin; tá tascanna, ceantair ghlac, rothail ama agus poolaí blocáilte uile in éigean don inearraí sin; níl aon chlaoch ar an bcos teas sceideal, agus níl aon ordur atomach.

Cuireann sé trí rud ar fáil do na sraitheanna uile: cruthú agus dlúithe tascanna, dlúithe tascanna de réir na teidime deiridh, agus seachadadh gcur isteach bacaithe chuig snáitheanna lasmuigh den chroí. Déantar imeachtaí críochnaithe a thabhairt isteach ag an tiomáint iarrthóra, ionas gur féidir leis an gcroílár céanna a bheith ag rith ar thiomáintí ardáin fíor nó ar chúlraí tástála deimhnitheacha atá i memori amháin.

## Tomhas Feidhmíochta

${ ./bench.md }

## Príomhgnéithe

- Comhaireamh tagartha atá claonta: úsáideann ceann tasc 56 chlóimh comhaireamh cuinge de ghnáth ar an snáithe úinéireachta, agus ní hionann agus comhaireamh iargúlta ach do mhodhanna dlúithe a chlónaíonn idir croíláir; is léamh agus scríobh de ghnáth iad dlúithe, clónáil agus scaoileadh áitiúla.
- Sleafhanna tascanna peagáilte: cúig mhéarlíne ó 128 go 2048 bhipéad, tairseach ó phágáin 16 KiB ailínithe ar 16 bhipéad; cnuasach bloic saor ar gach carn; níl aon ordur atomach ar an bcos teas an díorthaithe agus an chríochnaithe; ní athraíonn seoladh le linn saolré an táisc; nuair a fhilleann gach bloc ar fhad páigín, filleann an páigín go díreach ar an eilítíomadóir ginearálta; méarlíne nach bhfuil i n-úsáid ar feadh beart 1 Hz a leanunna tairgeann a cnuasach bloic ar an bpágán, mar sin ní choinníonn carnaí saora cuimhne ar feadh ama fada. Athra le h-ailíniú thar 16 bhipéad: naas chun eilítíomáin áireach iompraíoch.
- Gacháil nialasatomach bun: cuireann gacaí an athra bun do `block_on` na huimhrithe tagartha agus na bitheanna gachála i gcealla plána an inearraigh atá i bhfeidhm; níl aon ordur atomach ag gacháil áitiúil, ag cóipeáil ná ag scaoite; is é an gacaí atá curtha ar inearraí eile amháin a fheascfaítear ina thagartha láidir agus a thugann fógra trí réimse adamach. Seoltar gacháil idircharnach trí shleabh gada gan chlaoca; níl aon chlaoch in aghaidh gach gachála an tuath; ar shínéid díghníomhaithe, fanann sé ar shínéid idircharnach a bhfuil i lár a fheachtaithe ar dtús, ansin athraítear na tagarthaí áitiúla atá fós ann ina huimhrithe tagartha láidre, agus tarchuireann an t-inearraí deireanach a scaoileann iad na gcacaí atá moill.
- Faisnéis chomhthéacs aonair: tagann an gnéitheach isteach sa chomhthéacs uair amháin in aghaidh an timphill; úsáideann bileoga gachála, aghaidheacht ama agus tarrthú tascanna an staid isteach chéanna; timpeall gan athróirí a shamplaigh go mall an chloic an athchúlaíochta ar bheart 64 thimpill, agus níl aon ghlaoch ar an gclóc in aghaidh an timphill ar fháinníocht nó ar fháinníocht iomlán áitiúil.
- Gáinne oibrithe ag gacháil i gcéin: díreach nuair a shiubhail bileog i ndáirí idircharnach, nó nuair a fheiceann an t-athra bun gacháil i gcéin, athshocraítear an buiséad fanachta go `SHORT_SPIN_CNT`; gach gáinne nach bhfaigheann oibre a fhágann leath. Mar sin tá fáinníocht I/O inearraigh amháin gan gáinne ar bith roimh fháinníocht an chairn, agus nuair a bhfíonn táirgeoir i gcéin scoipe, glacann sé an chéad gacháil ina dhiaidh díreach.
- Níl tagarthaí ag tascanna: tascanna a dhíorthaítear trí chomhthéacs carnaí a chuir i gcomhartha uimhir an chomhthéacs, comhartha an bhosca isteach agus gearnán; sábháiltear uimhreacht tagartha amháin ar chruthú agus ar scaoite; tagann bileoga idircharnach go díreach ar an mbosca isteach sin, gan an cláras ginearálta a scannáil an tuath. Úsáidtear boscaí isteach de réir gearnáin, filleann bileoga atá caite ar an seoltóir, mar sin ní scríobhann gcacaí atá moill isteach sa chomhthéacs nua.
- Ciorcal réidh le scéal nialasach: ciorcal seasta 2 KB atá i gcónaí i mbac-chóireála cinéil, áit ar leith le láriona dlúithe is déanaí agus srait inmheánach sár-réimse a athúsáideann réimsí an cheann tasc; tar éis don mhargadh a bhogadh cúl, filleann an ciorcal ar a úsáid seasta.
- Tionól ama le hamas: tá roth ama le léarscáil bhit 64 shliotán agus ceithre leibhéal ina 4 KB san iomlán. Ríomhtar an chéad sprioc-am eile uair amháin trí rothlú na léarscáile bhit agus comhaireamh na n-núl ag an deireadh, agus fágtar na slotaí folmha ar fad ar lár; soláthraítear freisin `TimerSlot` neamhspleách ar féidir a athshuiteáil agus a chur ar ceal in situ. Is féidir le `with_tick_ns` an scála ama a athrú go 250 µs nó 500 µs; fanann an leagan amach ceithre leibhéal, 64 shliotán agus an t-úsáid 4 KB mar an gcéanna, ach gearrann sé an fad is féidir a léiriú thar roth iomlán de réir an scála. Baineann sprioc-amanna fo-scaile le bealach tapa nanasoicindí beachta; sula sroichtear iad, fágtar an liosta cheangailte gan athrú. Nuair a théann siad thar theorainn idirleibhéil, athdháiltear an liosta iomlán d’earcaí atá le himeartha go buaile, agus coinnítear ord FIFO laistigh den tsliotán céanna. Nuair a dhéantar cealú buaile, déantar athríomh amháin tar éis an luach is lú reatha a bhaint, rud a sheachnaíonn ath-scanadh gach ceann ar leith.
- Uaireadóir balla leisciúil agus crocaí tar éis dúise: léitear `now_ns` / `now_ms` an t-uaireadóir monatónach atá stóráilte i gcache an fheidhmí gach timthrialla; úsáideann `wall_clock_us` / `wall_clock_ms` coigeartú leisciúil chun glaonna córais `clock_gettime` ard-aimhreit a sheachaint; ceadaíonn `register_wake_hook` do phoill nascphointí nó meaisíní stádais crocaí íseal-íospartach a chlárú de réir ghlúine don fhillte ó dhúiseadh an chroí.
- Scaoileadh grúpaí meáite: roghnaíonn an grúpa scaoilteachta cúnta de réir an ama fhoirmiúil feidhmithe is lú; athraítear an t-athrú cotaí go buncheantair shainaitheanta réamh-ríofa, agus is leor iolrú-suimiú amháin agus gluaiseacht dheas amháin chun cuntas a dhéanamh, gan roinnt slánuimhreacha a thuilleadh; déantar cuntas gach poll de réir dhifríocht an uaireadóir bhalla, agus cuirtear teorainn uachtair ar gach cuntas le sleamhnán comhoibríoch; ní chuirtear am a ghabhann próiseas snáithíne an chroí faoi chois ag an gcóras oibriúcháin leis an ngrúpa a gabhadh; fiú má bhíonn blocáil fhíor laistigh de pholl, ní chuirtear ach sleamhnán amháin leis, mar tá sé ag úsáid an chroí ar fad go heisiach, agus ba cheart an tasc blocáilte a thabhairt don pholl blocála; fágann croíanna nach n-úsáideann grúpaí cúnta riamh an t-athshocrú folmha ar lár go hiomlán.
- Athchúlaíocht cuimhne saora: tairgtir gada 1 Hz le fáinníocht, is féidir le táibléid sleabh, poolaí buafra nó treoluas a úsáid chun cuimhne fhisiciúil shaora a fhilleadh, gan tasc amach amhain; tá na tairgthe i dtáibléad sleabh dlúithe le gearnán, is tairiseach ama an díchóimeáil agus an seiceáil beoite, agus úsáideann snap shna gada an buafar céanna, gan aon ailíniú sa stát seasta; tá méarlíne saora na táiblíde sleabh tascanna cuarsa ar an ngada sin freisin, agus ní chuirtear an chéad am athchúlaíochta sa choinníoll fanachta ach nuair a bhíonn bloic chnuasachta fíor ann.
- Polla blocáilte aonbharraithe: cruthaítear inearraí oibre nuair a thagann an chéad tasc blocáilte; éiríonn an t-inearraí féin tar éis damáiste fáinníochta; níl aon inearraí fágtha ar charnaí nach bhfuil an cumas blocála á n-úsáid; filleann toradh trí sheoladh luach amháin gan chlaoca, agus níl aon chlaoch ag an seiceáil sa fháinníocht; is earráid shocair a thagann as cealú agus as díghníomhú an pholla.
- Dúnadh in eagar: dúnann an execútálaí dlúithe bonn ar dtús, ansin cuireann sé tascanna gníomhacha ar ceal, glanann sé an roth ama, aghaidh leis an snáithe oibriúcháin, agus scaoileann sé an tiomáint i ndeireadh na bhfear; ní bhaineann dlúithe déanach ach le comhartha atá dúnta cheana.
- Dá dhra `no_std` + `alloc`: tugann an gné réamhshocraithe `std` cloic chórais, polla inearraí blocáilte agus aistriú earráide leabharlann caighdeánach; nuair a dhíghníomhaítear na gnéithe réamhshocraithe, compaillítear carnál an scéil, an rothla ama agus an bosca isteach bileoga go hiomlán; iompraíonn comhéagair sleabh aonair an staid áitiúil, is féidir le huasghraith neamhnósúil `register_bare_tls_hook` a úsáid chun cálibhí "uimhir an charnaú faoi láthyr + comhartha sleabh gach carnaú" a chláradh, le tairiseach statach charnaú 0 mar thuaim deighilte nuair nach bhfuil cláraithe.

## Fáillíocht comhaid

- `src/lib.rs`: forbhreathnú ar leibhéal an phacáiste agus easpórtáil na dcomhéadan poiblí.
- `src/task/`: ceann an tasg, comhaireamh tagartha le cothromaíocht, meaisín stádais agus láimhseálaithe bun-thasg.
- `src/slab.rs`: cache slotaí tasc de réir ghrád méide in aghaidh an chroí, bloic 16 KiB ar leathanaigh agus athchúrsáil ar leibhéal an leathanaigh.
- `src/tls.rs`: slota aontaithe do staid áitiúil an chroí, staid áitiúil an tsnáithín óstach agus crocaí slota do mheaisín fholamh.
- `src/cold_mutex.rs`: comhthráthacht don chonair fhuar: `Mutex` óstach nó glas rothair aon-bheart do mheaisín fholamh.
- `src/portable.rs`: comhchuibheas panice, deireadh le sáruithe comhaireamh tagartha agus cúlscaoileadh trí thabhairt suas.
- `src/waker.rs`: tábla dúise dhá chonair, údar dúise ar iasacht agus bosca isteach ticéad idir chroíthe.
- `src/queue/`: fáinne réidh, liosta sáraithe, buiséad comhoibríoch agus comhthéacs an chroí.
- `src/sched/`: comhpháirtíocht sárbhainte roille ama agus cúlra cothrom meáite (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: roth ama, bunphrimití codlata agus sármheasta, amaithe ciorclach, `TimerSlot` is féidir a athlódáil in áit, crocach aisghabhála 1 Hz (`ReclaimSlot`) agus crocach tar éis dúiseachta.
- `src/blocking.rs`: poll snáithíní blocála a cruthaítear de réir mar is gá agus a dhéanann éirí nuair a bhíonn sé folamh (nó `std` amháin).
- `src/blocking_job.rs`: aonad scrios cineáil do thascanna blocáilte, sliotán aonluach don toradh agus `BlockingHandle` (`std` amháin).
- `src/stack.rs`: ríomh íosleibhéal an staca do shnáitheanna oibre (`worker_stack_byte`, `std` amháin).
- `src/exec/`: timthriall an fheidhmí, uaireadóir an chórais agus ord an dúnta.
- `src/step.rs`: droichead neamhbhlocálach chun céim amháin a thiomáint i gcomhair ciorcad imeachtaí an óstach (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: geata rialaithe imill trí-staid chun codladh an chroí `CoreState` agus láimhseáil dúiseachta nasc díreach gan atómacht `TaskWakeRef`.
- `src/ui_wake.rs`: `UiWakeBridge`, droichead dúiseachta UI an óstach a chomhcheanglaíonn imill thar shnáitheanna.
- `src/join.rs`: láimhseálaithe nasc tasg agus leathnú toradh.
- `src/comb.rs`: `join`, `try_join`, `select` agus `Either` gan aon leithdháileadh.
- `src/error.rs`: cúiseanna teip tasg.
- `examples/exec_loop.rs`: léiriú iomlán: tasganna díorthaithe, tabhairt suas, tionól, blocáil agus glanadh ag an dúntas.

## Úsáid agus comhéadan

```rust
//! Draenáiltear `Executor` ar bhuaicín mock shocraithe: tascanna díorthaithe,
//! ligean comhpháirteach, fanacht ar sleep, interval agus timeout, tarrthú ciorcail blocáilte,
//! cuarsú tairg 1 Hz athchúlaíochta, agus taispeánat go gcealaítear tascanna cúla nuair a scriosar an t-earnáil,
//! tascanna cúla a chealaítear.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Áiríonn líon na n-adhmaid athchúlaíochta a fuair.
struct TickHook {
  /// Líon na n-adhmaid a fuair.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Snaidhmtear flág nuair a chaitear an t-athra atá aige.
struct DropProbe {
  /// Flág comhroinnte leis an inearraí príomha.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Luach bailithe don taispeáint.
struct Summary {
  /// Amhail ghearrán don tasc díorthaithe, arna léamh trí `JoinResultExt`.
  joined: u32,
  /// Amhail ghearrán don tasc a dhíorthaítear trí ionad saor.
  nested: u32,
  /// Amhail ghearrán don chiorcal blocáilte a tharraingíodh amach.
  offloaded: u32,
  /// Líon na n-adhmaid athchúlaíochta a fuair le linn codladh an athra bun.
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
    // Ligean triarú ag an tasc díorthaithe roimh an luach a thabhairt.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Léiríonn an t-ionad saor an comhthéacs a raibh an t-inearraí isteach ann.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Oibríonn an ciorcal blocáilte lasmuigh den charn, agus filleann an toradh trí fháinníocht.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Adhmaid amháin in aghaidh tráth, ón rothla ama 4 KB chéanna.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Tá an codladh inmheánach os cionn an cheadú amach, mar sin cealaíonn an rith ar dtús.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Is earráid chealaithe a shealbhóidh an tasc cealaith, seachas an luach a fhilleadh.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nuair a thríonann an chloic mhock gach beart, taitníonn an tairg 1 Hz.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fanann an tasc cúla anseo; cealaíonn scriosadh an t-earnáil é.
    // Cuimhnítear an phróin ag an t-athra, mar sin tarchuireonn tascanna gan pollú próin é fós.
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

Féach ar `examples/exec_loop.rs` le haghaidh taispeána iomlán, atá á rith ar chúlra tástála deimhnitheach.

## Comhéadan

### An Execútálaí

Faoi `std`, ceanglaítear `Executor<D, C = SystemClock>` go réamhshocraithe leis an gclog córais, ag comhcheangal comhthéacs aon chroí le tiománaí amháin; ar an gcóras amh (`not(feature = "std")`), níl clog córais ann, mar sin caithfear cineál an chlog a thabhairt go follasach do `Executor<D, C>`. Tacaíonn tionscnamh ghinearálaithe amháin leis an dá chineál tógála, agus ní scríobhtar seicheamh an chiorcail agus an múchta ach uair amháin.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: cruthaítear iad faoi seach le clog córais (go réamhshocraithe nó le comhchéim an rotha sainithe), le clog an tiománaí féin, nó le clog ar bith; níl `new` ná `with_tick_ns` ar fáil ach faoi `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: faightear an tiománaí, an comhthéacs croí, láimhseáil dúiseachta an chiorcail, isteach sa chomhthéacs, nó faightear geata rialaithe imill codlata `CoreState` an chroí sin.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: Giniúint tasc sa ghrúpa réamhshocraithe nó in `SchedGroup` sonraithe, agus cóis na grúpa sceidealaithe a shocrú nó a léamh.
- `spawn_blocking`, `set_blocking_cfg`: Socraíonn closún blocála, a chuid cumraíochta a shocrú sula gcruthaítear an pul; tá an dá cheann acu ann faoi `std` amháin.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Socraíonn nó léann buiséad pollála; roinntear `PollBudget` idir buiséad tasc comhoibríocha agus buiséad gán-pollála in stát an úsáideoira, léann `from_mode` `PollMode::BusyPoll` mar fhuinneog rothalach nach sáraíonn `MAX_BUSY_POLL_US` (50 µs), coinnítear buiséad bainistrithe do straitéis fanachta eile; scríobhann `set_backoff_from_profile` doimhneacht rothail agus tarchurtha ó phróifíl an ghardwara isteach i gcomhchumraíocht teith ginearálta.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Cuirtear nó baintear hacas athchuinge 1 Hz nó glaoch ar ais tuaslagaithe a chuirtear i gcrích nuair a fhilleann fanacht blocála.
- `set_ui_wake`, `clear_ui_wake`: Socraíonn nó baint `UiWakeBridge`, nuair a tharlaíonn tuaslagadh i gceann eile, meascann agus deontaíonn an fithis sheomra UI an ósta, agus athshocraítear lúinsin eisce go huathoibríoch ag tús gach `poll_step`.
- `block_on`: draenáil an t-athra bun. In aghaidh an timphill, nualáithrigh bileoga idircharnaigh ar dtús, aghaigh an rothla ama agus an gada athchúlaíochta, rith buiséad comhpháirteach amháin; ar an gcóis mhóthreoch carnaí amháin, nuair a bhíonn oibre fós sa cheantar áitiúil, i mbileoga ar feitheamh, nó i ngacháil an bhun, téann sé isteach sa thimpill eile díreach, ní fanann sé ach nuair a bhíonn na trí cheann riartha. Gan taimhnéirí agus an t-ardán `has_dirty_reclaim()` bréagach: cuir `None` isteach chun fáinníocht i bhfolait, má mhéid, fanacht teoranta de réir an cheadú amach is gana. Seiceáil ceantair folaigh áitiúil ar uimhreacht faid amháin, gan an fánna ghlac a scannáil. Timpeall gan cheadú, gan tairg athchúlaíochta agus an t-ardán glan: scaipeann sé léamh na gcloice, fanann an léamh ag suíomh an aghaidh deireanaigh; ceadú amach coibhéiseach agus bearta tréimhsiúla a chuirtear an sin i gcéanna ar an gclóc chun an léamh sin a nuashná, ansin déantaar ina am absalóideach. Má theabhaíonn tú isteach sa t-athra atá á draeáil agat féin, gheobhaidh tú earráid díreach.
- `poll_step`: Aistrítear buiséad áitiúil amháin go neamh-bhlocáilte; déantar cruithneacht I/O ag baint úsáide as `Duration::ZERO` go docht gan an snáithe a ghlaoch a bhlócaíocht, agus ar a fhilleann `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` chun fithis sheomra UI an ósta a eagrú don chéad scéide eile.
- Cuireann sé `Clock` agus `LocalSpawn` i bhfeidhm; dúnann sé na comharthaí, cuireann sé tascanna ar ceal, aghaidh leis an snáithe oibriúcháin agus scaoileann sé an tiomáint i gcomhthéacs dólaim díghéar.

Is é `Instant` bunphointe `SystemClock`, is tairsí aonair iad na léamha i ngéin-athaise, agus éirítear ó am caite an chórais; ní thugtar ach faoi `std`. Ar uasghraith neamhnósúil, cuireann an glaoiche a cheann féin `Clock` isteach trí `with_clock`.

### Comhthéacs Croí agus Tascanna

Coimeádann `CoreContext` ciorcal réidh, tábla tascanna gníomhacha, roth ama, bosca ionchuir ticéad idir chroíláir agus linéal bacaithe.

- `new`, `with_now_ns`: tógtar iad ó thosaigh zero nó ó léamh a sholáthraítear.
- `enter`: Téann isteach sa chomhthéacs go dtí go sarrann `CoreGuard`; giniúint `spawn` agus `spawn_in` tasc sa ghrúpa réamhshocraithe nó sa ghrúpa sonraithe; léann agus scríobhann `set_group_share` agus `group_share` cóis na grúpa.
- `drive_budget`, `drive_until_idle`, `drain_remote`: buiséad comhoibrithe a fhorghníomhú, rith go dtí folacht, nó próiseáil ticéad iargúlta amháin.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Aistríonn agus leanann líneama ama; léann `next_deadline_ns` comhscáil a nuasaítear ag gach ceangal, dícheangal agus aistriú, ní thógann an leanúint féin ón roth ama.
- `next_slab_reclaim_ns`: An buille 1 Hz eile le haghaidh athchuinge saobhach suíomhanna tasc, ní fhilleann sí ach nuair a bhíonn bloic chomhscáilte ann; nuair a bhíonn an léamh cheana ag `u64::MAX` agus bpuille eile ag sárú, ar a fhilleann `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; tá `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ann faoi `std` amháin.

Rialaítear an scuaine réidh le `CoreContext::drive_budget` agus `has_queued`; is sonraí leagan amach laistigh den crate iad `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` agus `clear`. Tugann `drive_budget` `DriveStat { polled, has_more }` ar ais. Is é `COOP_BUDGET` an buiséad comhoibríoch poiblí; is tairisigh leagan amach laistigh den crate iad an toilleadh fáinne, an teorainn ar leithligh LIFO agus an fhoirm sheasta, agus ní ainmnítear iad ón taobh amuigh.

- Ionad saor: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` – saor tasc don chomhthéacs atá isteach cheana, agus lean nó choigeartaigh meáchan an ghrúpa.
- Comhpháirtíocht trí thabhairt suas agus glacadh: aiseolaíonn `yield_now` `YieldNow` chun ualach amháin a thabhairt suas agus an hathordú a thabhairt do chuid FIFO; aiseolaíonn `maybe_yield` `MaybeYield`, agus ní thugtar suas é ach nuair a bhíonn an scian ama ídithe; léann `need_preempt`, `preempt_slice_ns` agus `set_preempt_slice_ns` agus socraíonn siad scian ama comhpháirteach gach croí (an réamhshocrú `DEFAULT_PREEMPT_SLICE_NS`).
- Grúpaí sceidealaithe meáite: sainíonn `SchedGroup` (lena n-áirítear `DEFAULT`, `from_raw`, `as_u8` agus `index`) uimhir an ghrúpa, le h-uasteorainn `MAX_SCHED_GROUP`; is é `DEFAULT_SHARE` an meáchan réamhshocraithe.
- Comhcheanglaitheoirí gan alocaid: déanann `join`, `try_join`, `select` agus `Either` polúil comhuaineach nó rás ar líon seasta argóintí ar stac an ghlaoiteora.
- Iompróirí tasc: soláthraíonn `RawTask` sceidealú, cealú, dúiseacht agus nascadh ar leibhéal an tasc; is conradh sceidealaithe é `TaskSched` a thugann tasc leis; is ceann tasc 56 bhaitéad seasta é `TaskHdr`; aiseolaíonn `current_owner_id` uimhir úinéara an snáithe reatha.

Cuirtear tasc cumhaire a fhann ar `JoinHandle<T>` ar an bport FIFO ag fógra críochnaithe, seachas sleabh gacháin is déanaí: de ghnáth chríochnaíonn comhthasc an chéid a d'chríochnaigh díreach sa chéad thimpill, agus rith an chomhghairm ar dtús a choinníodh ina bhaile arís. Cuireann `JoinHandle<T>` `Future<Output = ExecResult<T>>` faoi bhreith; faoi `std` is é `io::Result<T>` an t-ainm eile, agus ar an ghuth is é `hio_trait::IoResult<T>` gan bhrath ar ailíniú; cuireann sé `is_finished`, `cancel`, `detach` agus `abort` ar fáil. Cuireann `JoinResultExt` `exec_error`, `is_cancelled`, `is_panicked` agus `unwrap_or_cancel` ar an toradh, chun cealú agus foighne a dhéanamh a aithint.

### Am

Is roth ama léarscáile bhit ceithre leibhéal é `TimerWheel`; clúdaíonn `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` agus `next_deadline_ns` an ceangal, an dícheangal, an dul chun cinn agus an tseiceáil; is tairisigh leagan amach laistigh den crate iad `SLOT_CNT` agus `WHEEL_SPAN`; is é `NS_PER_TICK` an scála réamhshocraithe poiblí, agus is é `NS_PER_TICK_NZ` a fhoirm `NonZeroU64` do thógálaithe scála; tuairiscíonn `tick_ns` agus `span_ns` an scála reatha agus an fad is faide is féidir a léiriú. Ríomhtar `WHEEL_SPAN` i gcónaí i scálaí (2²⁴ pic), mar sin `span_ns = WHEEL_SPAN × tick_ns`: faoin réamhshocrú, is ionann 1 ms agus thart ar 4.7 uaire an chloig, 250 µs agus thart ar 70 nóiméad, agus 125 µs agus thart ar 35 nóiméad.

Aiseolaíonn `sleep` agus `sleep_until` `Sleep` ina bhfuil `TimerNode` leabaithe, gan chuimhne a alocaid; tionscnófar an nod ar an toirt ag an gcéad pholúil, agus mar sin tá an future inmheánach réidh cheana féin; ní dhéanann `Timeout` nach ndéanann polúil ach an tuairisc le haghaidh uainchríoch a scríobh, gan nod a thógáil; roimh a chéad pholúil, aiseolaíonn `node` `None`. Aiseolaíonn `timeout` agus `timeout_at` `Timeout<F>`, agus tuairiscíonn `Elapsed` an t-amach; aiseolaíonn `interval` `Interval`, agus forbraíonn `tick` de réir na tréimhse agus fágann sé na beatanna cúlaithe ar lár. Glacann `Deadline` le `Instant` (`std` amháin) nó le léamh nananosa. Is sliotán taimhre atá inúsáidte arís é `TimerSlot`, ar féidir `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` agus `poll_elapsed` a dhéanamh air go háitiúil; nuair a athshocraítear é don uainchríoch chéanna, níl ann ach oibríocht fholamh.

Léann `now_ns`, `now_ms`, `try_now_ns` agus `try_now_ms` an clog monatóireachta ón nóiméad a ndeachaigh isteach sa chomhthéacs; léann agus scríobhann `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` agus `try_set_wall_clock_us` (`std` amháin) clog balla Unix a choigeartaítear go leisciúil.

Bainistíonn `register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` na hookanna athghabhála 1 Hz a théann isteach sa chomhthéacs, le tréimhse `RECLAIM_INTERVAL_NS`; tuairiscíonn `TimerStat { fired, reclaimed }` líon na nod a spreagadh agus líon na hookanna a rith i gceann dul chun cinn amháin. Cláraíonn `ReclaimId` an comhthéacs úinéara agus eochair shliotáin le glúin, agus tá sé `!Send`; bainistíonn `ReclaimSlot` clárú idempotent agus díchlárú deireanach laistigh den struchtúr óstach trí RAII. Bainistíonn `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` agus `WakeHookId` calláin ísealchostais a ritear láithreach tar éis don chroí a bheith dí-bhacaithe.

Cláraíonn `WeakReclaim<T>` tar éis `Rc<T>` a lagú go réabairt lag; ní shíneann creith na hathchuing saol an chumtaigh: gach creith, ní dhéanann sé ach iarracht amháin é a uasghrádú, nuair a bhíonn an cumtaí scaoilte bíonn sé mar oibríocht nialasach, faigheann `is_alive` agus `has_reclaim` `false` araon, agus deirtear leis an imlíbhe folmha a stad gan teorainn de bharr seo. Cuimsíonn `new` an cumtaí, agus seiceáil `is_alive` beo go díreach.

Nuair a bhíonn an clog forbartha go `u64::MAX`, níl aon bheart eile ann: aiseolaíonn ceist ar uainchríoch athghabhála `None`, agus láimhseáiltear spreagadh mar gan uainchríoch; ní dhéanann an timthriall aistriú folamh gan uainchríoch, agus ní dhéantar na hookanna a rith arís gach babhta.

### Linéal bacaithe

Tá an polla blocáilte iomlán faoin ghné `std`. Ní chruthaíonn `BlockingPool` an chéad inearraí oibre ach ag an gcéad `spawn`; éiríonn inearraí a bhí saor thar `idle_timeout` féin.

- Cruthaíonn `new(cfg)`, `with_wake(cfg, wake)` poil de réir na socrú, agus tá foinse tógáil imlíbhe ag an dara ceann.
- `spawn`: cumradh bacaithe a chomhlánú agus `BlockingHandle<R>` a thabhairt ar ais.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: línte a fhiosrú nó an linéal a dhúnadh.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: is é `DEFAULT_MAX_THREAD` an uasteorainn réamhshocraithe, agus is é `DEFAULT_IDLE_TIMEOUT` an réamhshocrú do neamhghníomhaíocht; is hook é `WorkerInit` a ritear uair amháin sula n-éiríonn gach snáithe oibre le tasc ar dtús; níl aon oibríocht ann mar réamhshocrú, agus féadfaidh an t-ardán é a úsáid chun nascadh le croíí éifeachtúlachta fuinnimh nó QoS cúlra a shocrú.
- Cuireann `BlockingHandle` `Future<Output = io::Result<R>>` i bhfeidhm, ag soláthraí `is_finished`, `cancel` agus `abort`; má fhágtar an lámhleabhar, cuirtear an tasc ar ceal.
- `spawn_blocking`, `try_spawn_blocking` agus `worker_stack_byte`: cuireann siad clúdach isteach sa chomhthéacs isteach reatha, nó ríomhann siad bunstac na snáithe oibre (8 MiB ar a laghad, mar fhreagairt ar `RUST_MIN_STACK`).

### Dlúithe idir chroíláir agus earráidí

- `WakeDrainQueue` agus `WakeReturn`: is bosca isteach ticéad é `WakeDrainQueue` ar thaobh an snáithe úinéara, agus socraíonn `set_remote_wake` foinse spreagtha timthriallach; is iompróir táirgeoir é `WakeReturn` a thugtar don snáithe iargúlta. Téann ticéid idir chroíí díreach chuig an tseoladh bosca isteach a thaifeadadh sa tasc, gan aon chlárclár ná glas; athúsáidtear an bosca isteach de réir glúin, agus seoltar aon ticéad nach n-oireann don ghlúin ar ais chuig an seoltóir; nuair a scriostar an comhthéacs, filíonn sé ar an bpoll athúsáide laistigh den phróiseas.
- `CoreState` agus `TaskWakeRef`: cuimsíonn `CoreState` rialú sáraithe taistil thar snáitheanna agus eisiúnaíonn sé na ceithre chomhthuar `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` agus `CORE_PENDING`; is iompróir dúiseachta 8 bhaitéad atá ceangailte go díreach agus atá neamhatomach é `TaskWakeRef`, agus déantar é a thógáil, a dhúiseacht agus a scaoileadh go neamhatomach sa snáithe úinéara.
- `UiWakeBridge`: comhcheanglaíonn sé comharthaí dúiseachta thar snáitheanna timpeall ar `UiWakeAdapter` an ardáin, agus soláthraíonn sé `new`, `adapter`, `is_armed` agus `rearm_latch`.
- `BareCoreTlsSlot` agus `register_bare_tls_hook`: ar fáil ach amháin nuair nach bhfuil `feature = "std"` ar siúl, chun sliotáin statacha agus calláin gach croí a fhoilsiú ar ardáin neamhchórais.
- `ExecError`：a idirdhealú idir cealú tasc, panac tasc, easpa feidhmí agus feidhmí dúnta; faoi `std`, tiontaítear é go `std::io::Error`, agus ar mheaisín bhocht, tiontaítear é go `hio_trait::IoError`, agus códaítear an chúis shonrach i réimse an chórais bhunaidh, rud a fhágann gur féidir le `JoinResultExt` fós idirdhealú a dhéanamh idir cealú agus panac. Coinníonn `TaskWakeRef` láimhseáil adamhach 8 bhait, agus coinníonn `TaskHdr` 56 bhait; tá an dá cheann socraithe ag `assert_size!` ag an am compaiteoireachta.

## Mionsonraí Tomhais Feidhmíochta

${ ./bench/detail.md }
