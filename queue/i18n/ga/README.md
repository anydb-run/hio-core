# hio_queue

Comhpháirteanna scuaine gan ghlas agus cuimhne chomhroinnte idirphróiseas do fhaidhímhrithe hio. Soláthraíonn siad ciorcail le teorainn, trasdúil le toilleadh 1, scuaine scoilte gan teorainn, ina measc ciorcail agus slabanna leathanaithe ar mhapáil chomhroinnte cuimhne. Ar an taobh spreagtha, soláhtar comharthaí trí-staid, seachaint atá eolasach faoi thopolóis, fanacht seolta laistigh de phróiseas, agus tiomántaithe futex idirphróiseas agus wait-on-address.

Ní úsáideann an scuaine féin ach oibríochtaí atamacha; déantar stopadh agus spreagadh trí ghlaonna córais an ardáin, agus ar chórais nach bhfuil bunphrimití fanachta seolta acu, déantar filleadh ar thábla buicéad athbhreithnithe laistigh den phróiseas. Téann ciorcail, scuaine aonshliotáin agus scuaine scoilte laistigh den phróiseas uile tríd an gcomhéadan `RawQueue`, ionas nach gá don roghnóir ná don loighic fanachta idirdhealú a dhéanamh idir cineálacha scuaine.

## Meastóireacht ar fheidhmíocht

${ ./bench.md }

## Príomhthréithe

- Scoilteadh línte taisce: déantar `CachePad` a chomhthreomhú le líne taisce an ailtireachta sprioc (128 bait ar x86_64, aarch64, arm64ec agus powerpc64), agus bíonn comharthaí an táirgeoir agus an tomhaltóra ar línte éagsúla, chun bréagsheachtain a sheachaint.
- Ciorcal le teorainn: leagtar na heagarra sliotán de `SpscRing`, `MpscRing` agus `MpmcRing` de réir toillidh loighciúil; léimfidh uimhreacha vótála thar suíomhanna deiridh neamhúsáidte i ngach timthriall, agus ní léann an táirgeoir comhartha an tomhaltóra sa phríomhbhealach. Tacaíonn `SpscRing` agus `LazySpscRing` le brú isteach agus tarraingt amach i mbaisc, agus tacaíonn `MpscRing` le tarraingt amach i mbaisc; ní dhéanann `LazySpscRing` cuimhne sliotán a leithdháileadh sula ndéantar an chéad scríbhneoireacht.
- Trasdúil aonshliotáin: úsáideann `OneSpsc` aon sliotán amháin agus focal staid atamach; úsáideann `OneMpsc` agus `OneMpmc` dhá shliotán agus uimhreacha vótála; tá an toilleadh loighciúil socraithe ag 1, stóráil inlíneach, gan leithdháileadh cuimhe stac.
- Scuaine scoilte: níl teorainn uachtair ag toilleadh `SpscSeg`, `MpscSeg` agus `MpmcSeg`; eagraítear teachtaireachtaí i mbloic, agus téann bloic a léitear isteach sa pholl cúltaca; i riocht cobhsaí, ní ghlaontar an t-aleatán arís agus arís eile.

  Tá staid `WRITE`, `READ` agus `DESTROY` ag gach sliotán laistigh den bhloc, agus déanann an t-údar deireanach an bhloc iomlán a athchúrsáil.

  Glacann an táirgeoir uimhir vótála le CAS; glacann an táirgeoir a ghlaonn an sliotán inúsáidte deireanach laistigh den bhloc an chéad bhloc eile sula scríobhtar an luach, ionas nach rachaidh an t-údar thar bhloc a athchúrsáileadh cheana féin agus é ag lorg an bhloic eile.

  Ní léann údair `MpscSeg` ach sliotáin a eisíodh cheana féin; glacann údair `MpmcSeg` uimhir vótála ar dtús, ansin fanann siad go scríobhfaidh an táirgeoir comhfhreagrach an luach.

  Tá `MpmcShardSeg` ann do MPMC gan teorainn, le sraitheanna ar leith do gach snáithigh táirgeoireachta: is scuaine scoilte neamhspleách í gach sraith, coinníonn gach ceann a phrótacal athchúrsála iomlán féin, ní dhéanann na táirgeoirí ná na húsáideoirí iomaíocht ar an líne vótála chéanna a thuilleadh, agus ní scanann na húsáideoirí ach na sraitheanna a úsáideadh de réir an bhíoma `used`.

  Suiteáiltear sraitheanna de réir na dtaithí, ní choinníonn gach ceann ach líon beag bloic chúltaca; ní dhéantar bloic theachtaireachta a leithdháileadh do shraitheanna neamhúsáidte.
- Comhartha spreagtha: coinníonn `AwakeFlag` trí staid — `IDLE`, `NOTIFIED` agus `AWAKE`; nuair atá an sprioc spreagtha cheana féin, filltear láithreach le `mark_notified`; má fhaightear amach go bhfuil spreagadh duine eile fós ar siúl, fanfar ar dtús go mbeidh an glacadh bunaithe; má tharraingítear siar é, glacfar arís agus glaofar an glaoch chórais; fileann `reset_to_idle` an spreagadh a bhí i gcomórtas leis an bhfillte, chun spreagadh a chailleadh a sheachaint.
- Geata coitianta don chodladh: cuireann `SleepGate` staid rialaithe geata, líonadh líne taisce agus `light_barrier` / `heavy_barrier` le chéile in áit amháin, chun iad a roinnt idir an roghnóir, croílár an fheidhmithe agus lúb an chomhéadain. Is iad na staideanna: `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: tar éis glactha, fanfar ar dtús ag `PENDING`; ní chuirtear `SIGNALED` ach nuair a éiríonn leis an spreagadh; má theipeann air, filltear ar `ARMED`; dá bhrí sin, fanfaidh an taobh a fheiceann glacadh ar siúl go mbeidh sé bunaithe, seachas spreagadh nach raibh seolta a mheas mar fhógra. Nuair a theipeann ar an spreagadh, baintear an bit `NOTIFIED` de `AwakeFlag`, ionas nach gcuirfidh marc ón iarracht roimhe seo bac ar an athiarracht.
- Trasdúil aon-uaire: úsáideann `oneshot` `fetch_or` amháin chun an luach a fhoilsíú agus an t-údar a spreagadh; is leor don ghlacadóir é a léamh uair amháin; stóráiltear wakers asionraigh inlíneach, ní dhéantar iad a dhúblú le heachtraí athfhiosrúcháin; tacaítear le heachtraí asionraigh, glacadh neamhbhlocáilte, cealú ag an nglacadóir agus dúnadh bunaithe ar drop.
- Seachaint agus stopadh: forbraíonn `Backoff` agus `BackoffCfg` dhá leibhéal buiséide — spinn agus tabhairt suas; roghnaítear luachanna réamhshocraithe de réir ailtireachta agus líon na gCPU atá ar fáil; féadfar an socrú foriomlán a thiontú le `set_cfg`. Soláthraíonn an modúl `park` `wait`, `wait_timeout`, `wake_one` agus `wake_all` laistigh den phróiseas, ina measc `Doorbell` a bhfuil bacainní neamhshiméadracha comhfhreagracha aige.
- Comhéadan bunúsach scuaine: cuirtear brú isteach, tarraingt amach, fiosrú fad agus toillidh go léir faoi cheann `RawQueue`; úsáideann `RawSelectQueue` `try_select` chun token a fháil agus `read_token` chun eilimintí a ghluais; i gcur i bhfeidhm MPMC, ghlactar le sliotán le linn an chéime roghnúcháin.
- Ríomhtar méarloirigh leaganach an chinn cuimhne chomhroinnte le FNV-1a áitiúil; ní úsáideann ciorcail agus slabanna comhroinnte aon leabharlann hashála; ní úsáidtear `ihash` ach do thaisc d'fhanacht tábla comharthaí ainmnithe Windows.
- Fanacht idirphróiseas: cuirtear `SharedPark` ó [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) i bhfeidhm ag `OsSharedPark`; úsáideann macOS `os_sync_wait_on_address`, agus úsáideann Linux `FUTEX_WAIT_BITSET` le teorainn ama ar an n-uaireghéan monatóireach. Cuirtear an tábla comhairde fanachta isteach i mhapáil chomhroinnte ag `ShmParkTable` agus `ShmParkCtx`, agus déantar tarrthálacha a ríomh de réir bhunfhreastail na mapála.
- Ciorcail agus slabanna cuimhne chomhroinnte: léirítear na comharthaí inmheánacha de `ShmSpscRing` agus `ShmMpscRing` mar tharrthálacha baithe i gcomparáid le bunfhreastail na mapála, rud a fhágann gur féidir iad a chur le seoltaí fíorúla éagsúla i bpróisis éagsúla; soláthraíonn `ShmPagedSlab` léamh snámhthoilte le leathanaigh sheasta, bíoma agus seqlock ginealaíoch.

## Rialú tréithe

- `default`: cuirtear `std` agus `shm` ar siúl le chéile.
- `std`: cuirtear `hio_trait/std`, `thiserror?/std`, `libc` agus (do spriocanna Windows amháin) `ihash` ar siúl freisin. Cuirtear fanacht seolta laistigh den phróiseas agus doorbell (`park`, `Doorbell`, `OsSharedPark`), trasdúil aon-uaire `oneshot`, tiontú ó `ShmError` go `std::io::Error`, agus socrú seachanta atá braitheach ar líon na gCPU; úsáidtear `ihash` do thaisc d'fhanacht tábla comharthaí ainmnithe Windows.
- `shm`: Iompórtáiltear `thiserror`. Cuirtear isteach `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` agus `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Ceadaíonn sé `std` in aonar leis. Cuirtear isteach cuntasóirí cúlaithe tréadúil-áitiúil agus cuntasóirí inflight (`spin_stat::Stats`, `take` agus `record_*`), chun cabhrú le uirlisí tomhais an chéim a chur le tréad; tá cuntasóirí an roghnóra in `hio_chan::spin_stat`. Díghnéáilte go bhunúsach; nuair a bhíonn sé ceadaithe, cúpla ordur breise a bhaineann le gach céim cúlaithe.

Nuair a dhíghnéalaítear `std` (`--no-default-features`), compílítear an croí iomlán le `#![no_std]` + `alloc`: tá fáinne in-nós, cúipeoí aon-slua, cúipeoí rannánacha, `Backoff`, `AwakeFlag` agus `ShmParkTable`/`ShmParkCtx` fós in úsáid; athraíonn an chéim cailleadh sa chúlú go `core::hint::spin_loop()`, agus úsáideann na bacáin `fence` chandamach amháin; baintear `park`, `Doorbell`, `OsSharedPark` agus an tiontú `std::io::Error` amach. Má dhíghnéalaítear `shm` freisin, baintear fáinne cuimhne comhroinnte, slabs cuimhne comhroinnte, `ShmError` agus an bhaint le `thiserror` amach, agus sa chás sin níl `std`, `libc` ná `windows-sys` sa chrainn bríoch.

## Socrú comhad

Ní choinneoidh ach na himpleachtaí a ghairtear as in-árach ar bhun na ngrádú `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); tá na modúin eile príobháideacha, agus soláthraítear na gnéithe poiblí go coibhneasta ón bhfréamh an crate.

- `src/lib.rs`: Déclaráidí modúl, geataí gné agus tairgtí poiblí.
- `src/raw.rs`: an trait `RawQueue` agus `RawSelectQueue`.
- `src/pad.rs`: an pacaire comhailiúcháin líne-taiseach `CachePad`.
- `src/lap.rs`: Oibríochtaí uimhreacha ticéit agus máipíocht sleamhnan do fháinne teoranta.
- `src/heap.rs`: Grúpáil ghabhála heap i glibc, chun seachaint gach scoradh a fheabhaíonn gairid `malloc_trim`.
- `src/shm_util.rs`: Cabhair do chomhailiú, ríomh leagan amach agus seiceáil teorainneacha an réigiún comhroinnte.
- `src/spsc_ring.rs`: Fáinne SPSC theoranta agus athrúchán dáilíochta laosach.
- `src/mpsc_ring.rs`: Fáinne MPSC theoranta.
- `src/mpmc_ring.rs`: Fáinne MPMC theoranta.
- `src/turn_ring.rs`: An fháinne uimhreacha ticéit a roinntear idir `MpscRing` agus `MpmcRing`, cineál inmheánach, ní tairgtar in-árach.
- `src/seg_spare.rs`: An pailliún bloic easpa `SparePool` agus an prótacal bloic `SpareBlock` do chúipeo rannánach, cineálacha inmheánacha.
- `src/one.rs`: Cúipioí SPSC, MPSC agus MPMC le toilleadh 1.
- `src/seg_spsc.rs`: Cúipeo rannánach SPSC gan teorainn.
- `src/seg_mpsc.rs`: Cúipeo rannánach MPSC gan teorainn, aon fhéin ticéit, FIFO coibhneasta trasghiniúint.
- `src/seg_shard.rs`: Meicníc carraige a roinntear idir cúipioí caidéalacha MPSC agus MPMC: taisce carraige tréadúil, tábla cruthaithe laosach, comhbhá chéad shuiteála, ghabháil bloic easpa, scanáil léaráid bítí agus scriopadh (gné `std`).
- `src/seg_mpsc_shard.rs`: Athrúchán caidéalach de chúipeo MPSC gan teorainn de réir thréad giniúint, gach carraig le `MpscSeg` ar leith, FIFO laistigh de thréad amháin, tráthúl tras-thréad (gné `std`).
- `src/seg_mpmc.rs`: Cúipeo rannánach MPMC gan teorainn, aon fhéin ticéit, FIFO coibhneasta trasghiniúint.
- `src/seg_mpmc_shard.rs`: Athrúchán caidéalach de chúipeo MPMC gan teorainn de réir thréad giniúint, gach carraig le `MpmcSeg` ar leith, scanann an t-úsáideoir gach carraig; FIFO laistigh de thréad amháin, tráthúl tras-thréad (gné `std`).
- `src/awake.rs`: Comhartha cuitrithe trí-stáit.
- `src/sleep_gate.rs`: Geata codláin `SleepGate`, lena n-áirítear stáit in-íoc `PENDING`.
- `src/oneshot.rs`: Handshing aonair aon-uimhir `OneshotTx`, `OneshotRx` agus `oneshot` (gné `std`).
- `src/backoff.rs`: Cúlú inbhraite agus cailleadh.
- `src/park.rs`: Anchóiriú in-nós, cuitriú agus doorbell (gné `std`).
- `src/barrier.rs`: Bacáin cuimhne ar na teorainneacha cuitrithe, roinnthe i gceithre ghrúpa.
  - Peairrí asaiméadraithe: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Nuair a chláraíonn Linux `membarrier` tarchéim, tá bacáin chandamacha nialasach ar an mbealach te; úsáideann Windows `compiler_fence` in éineacht le `FlushProcessWriteBuffers` ar an mbealach fhuar; aithníonn `light_barrier_free` an bhfuil an leath éadrom áitiúil saor ó bhacáin chandamacha, chun do ghlacáire aghaidh a roghnú idir dhá phrótacal.
  - SC siméadrach: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Cabhair léimh tar éis RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Bacán páirce: `park_fence`.
- `src/park_shared.rs`: Tiúchan `SharedPark` tras-nós (gné `std`) agus tábla fanachta comhroinnte gan `std` ar fáil.
- `src/shm_ring.rs`: Fáinne cuimhne comhroinnte SPSC agus MPSC (gné `shm`).
- `src/shm_slab.rs`: Slab earránach cuimhne comhroinnte (gné `shm`).
- `src/spin_stat.rs`: Cuntasóirí cúlaithe tréadúil-áitiúil agus cuntasóirí inflight (gné `spin-stats`).
- `src/error.rs`: `ShmError` (gné `shm`).

## Úsáid agus eangaíl

Déantar ciorcail inmheánacha próisis, cainníonna aonshliotáin agus cainníonna roinnte a chur chun feidhme go léir mar `hio_queue::RawQueue`. Tá modhanna ag an dá cheann isteach agus amach `unsafe`: ní mór don ghlaoiteoir a chinntiú nach bhfuil ach an líon ceadaithe de tháirgeoirí agus tomhaltóirí ag gach cainníocht: SPSC le haghaidh táirgeoir amháin agus tomhaltóir amháin, MPSC le haghaidh roinnt táirgeoirí agus tomhaltóir amháin, agus MPMC le haghaidh aon líon. Is clárléinte léite-amháin iad `len`, `cap`, `is_empty` agus `is_full`, agus is féidir iad a roinnt go sábháilte. Léiríonn clibeanna `MultiProducer` agus `MultiConsumer` go gceadaíonn cainníocht roinnt táirgeoirí nó tomhaltóirí faoi seach; úsáideann conairí ardleibhéil iad seo chun srian a chur le clónú láimhseálaithe na gceann isteach agus amach. Ní chuireann `LazySpscRing` chun feidhme ach `RawQueue`; cuireann na ciorcail theoranta, na cainníonna aonshliotáin agus na cainníonna roinnte eile `RawSelectQueue` chun feidhme freisin, chun go bhféadfaidh roghnóir sonraí a fháil i dhá chéim.

### Ciorcail theoranta

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SÁBHÁILTEACHT: Is é an sampla seo an t-aon táirgeoir agus an t-aon tomhaltóir.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Faightear an leagan iomlán in oibríocht in `examples/queue_basic.rs` (léirítear ann freisin aistriú aonshliotáin agus cainníonna roinnte).

Cruthaíonn `SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` agus `MpmcRing::new(cap)` cainníochtaí a bhfuil toise loighciúil `cap` acu.

Cuireann `SpscRing` agus `LazySpscRing` `unsafe push_batch` agus `unsafe pop_batch` ar fáil; cuireann `MpscRing` `unsafe pop_batch` ar fáil (ní mór don ghlaoiteoir a bheith ina n-aon tomhaltóir amháin). I SPSC, cuireann `unsafe pop_batch_mapped` an chlárléiteoir an tomhaltóra chun cinn fiú má tharlaíonn panic sa chlóis mhapála; ní léitear arís na slotaí a tugadh faoi láthair. Níor cheart don chlóis mhapála an ciorcal céanna a ghlaoch arís. Ní dhéanann `LazySpscRing` an t-arrachtaí slotaí a leithdháileadh roimh an gcéad scríbhneoireacht; tuairiscíonn `is_allocated` an staid sin.

Comhroinneann `MpscRing` agus `MpmcRing` an ciorcal inmheánach ticéad `TurnRing`, a shonraíonn suíomh na slotaí de réir uimhir an ticéid. Úsáideann siad stiallacha `Release` chun eilimintí a fhoilsiú, chomh maith le bacainní neamhshiméadracha (bacainn éadrom ag an táirgeoir agus bacainn níos troime ag an gcéann a bhfuil sé ag fanacht leis), agus comhcheanglaíonn siad iad féin le heispéidil cainníochtaí folmha an roghnóra. Ní dhéanann an taobh tomhaltais de `MpscRing` ach a chaché féin a scríobh; ní úsáideann sé CAS.

### Aistriú aonshliotáin agus cainníonna roinnte

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SÁBHÁILTEACHT: Is é an sampla seo an t-aon táirgeoir agus an t-aon tomhaltóir.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

Ní ghlacann `OneSpsc::new()`, `OneMpsc::new()` ná `OneMpmc::new()` toise; tá an toise loighciúil socraithe ag 1, agus tá an staid agus na slotaí comhshuite istigh sa struchtúr.

Cruthaíonn `SpscSeg::new()`, `MpscSeg::new()` agus `MpmcSeg::new()` cainníochtaí gan teorainn. Ní thugann `push` earráid ar ais, ach tá sé `unsafe` agus ní mór don ghlaoiteoir a bheith ina n-aon táirgeoir amháin; tá an riail chéanna i bhfeidhm maidir le `try_pop` agus an t-aon tomhaltóir amháin. Scaoileann `trim_spare` bloic as an bpiscín cúltaca agus tugann sé an líon ar ais.

### Dúiseacht, cúiteamh agus parcadáil

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Seoltaí: má tá an sprioc dúisithe cheana, tugtar true ar ais gan gá le glao córais; mura bhfuil dúiseacht atá ar siúl socraithe fós, déanann an seoltaí féin an glao córais
let already_awake = flag.mark_notified();
// Ciorcal an sprioc: foilsíonn IDLE agus tugann sé ar ais an bhfuil dúiseacht iomaíoch ann
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Faightear an leagan iomlán in oibríocht in `examples/wake_backoff.rs`.

Tugann `new` ar `AwakeFlag` an staid `AWAKE` ar ais; glanann `set_awake` fógraí atá fós le próiseáil, agus foilsíonn `reset_to_idle` `IDLE` sula dtéann an sprioc chun codlata. Cláraíonn `mark_notified` an dúiseacht agus tuairiscíonn sé an raibh glao córais riachtanach an uair seo: má tá an sprioc dúisichte, tugtar fíor ar ais; má tá an bit `NOTIFIED` ann amháin, ciallaíonn sé go bhfuil glao seoltaí eile fós ar siúl. Déanann rothlú teoranta ar dtús chun fanacht go mbeidh sé socraithe; má théann an sprioc in `AWAKE`, meastar gur seoladh an fógra, agus má tharraingítear an glao ar ais, déantar é a ghlacadh arís agus tugtar bréag ar ais, ionas gur féidir leis an nglaoiteoir glao córais a thionscnamh arís.

Socraíonn `BackoffCfg::new(spin_limit, yield_limit)` an buiséad; úsáideann `Backoff::new` an socrú foriomlán reatha, úsáideann `with_cfg` socrú follasach, glacann `with_profile` `HardwareProfile` chun doimhneachtaí rothlaithe agus tógála a thomhas, agus úsáidtear `for_selector_wait` le haghaidh fanachta bhacainne an roghnóra. Cuirann `spin`, `snooze` agus `yield_now` an seicheamh chun cinn; tuairiscíonn `is_done` an bhfuil an buiséad ídithe, agus athraonann `reset` é. Sáraíonn `set_cfg` an socrú ar leibhéal an phróisis, agus tugann `active_cfg` an socrú atá i bhfeidhm ar ais.

Déanann `wait`, `wait_timeout`, `wake_one` agus `wake_all` sa mhodúl `hio_queue::park` oibríochtaí ar `AtomicU32`. Cuireann `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` agus `park_until` ar fáil.

### Comhéadan bunúsacha cainníochta

Sainíonn `RawQueue` `Item` agus `IS_BOUNDED`, agus cuireann sé na modhanna seo a leanas ar fáil:

- `unsafe try_push_ptr`: bogann eilimint ó phointéar; má éiríonn leis, aistrítear úinéireacht na heiliminte go dtí an cainníocht.
- `unsafe try_push` agus `unsafe try_push_one`: brúitear eilimint de réir luacha; má theipeann, tugtar an luach ar ais; ní mór don ghlaoiteoir a bheith ina tháirgeoir ceadaithe don chainníocht. Ní dhéanann `try_push_one` ach aon tástáil amháin: má tá an ciorcal lán, teipeann láithreach gan an rothlú sásta a dhéanamh ag an seoltaí bacainne nuair a bhíonn an ciorcal lán. Úsáidtear é le haghaidh seoltaí as comhthráth agus le haghaidh `try_send` chun an buiséad athdhéanmharthana a rialú féin.
- `unsafe try_pop` agus `unsafe try_pop_final`: baintear eilimint; ní mór don ghlaoiteoir a bheith ina thomhaltóir ceadaithe don chainníocht. Úsáidtear an dara modh chun athsheiceáil a dhéanamh i gcásanna fanachta agus conairí roghnúcháin.
- `len`, `cap`, `is_empty` agus `is_full`: seiceálann siad fad agus toise na cainníochta; i gcás cainníochtaí gan teorainn, tugann `cap` `None` ar ais.

Cuireann `RawSelectQueue` `Token` agus `CLAIM_ON_SELECT` leis, agus cuireann sé na modhanna seo a leanas ar fáil:

- `unsafe try_select`: déanann iarracht an chéad eilimint inléite eile a roghnú agus tugann sé token ar ais; má tá `CLAIM_ON_SELECT` fíor, glactar leis an tslota freisin.
- `unsafe read_token`: baintar an eilimint de réir an token.
- `unsafe drop_token`: caithfidh sé tokení atá i bhfáinne ach nach bhfuil léite; ní mór é a ghairm nuair atá `CLAIM_ON_SELECT` fíor.

Tá `CLAIM_ON_SELECT` fíor in `MpmcRing`, `OneMpmc`, `MpmcSeg` agus `MpmcShardSeg`, agus bréagach sna cur i bhfeidhm eile.

Ailíneálann `CachePad<T>` luachanna de réir línte taisce; cruthaítear iad le `CachePad::new`, agus coinníonn na réimsí poiblí an luach inmheánach go díreach.

### Fanacht idir phróisis

Cuireann `OsSharedPark` cur i bhfeidhm ar `hio_trait::SharedPark` do `wait_u32`, `wake_one` agus `wake_all`. Ar macOS, réitítear `os_sync_wait_on_address` le `dlsym`; ar Linux, úsáidtear `FUTEX_WAIT_BITSET` agus teorainn ama uaireadóir monotonach; úsáideann Miri tábla inmheánach próisis; ar chórais eile, filleann siad `Unsupported`. Roinntear an tábla inmheánach próisis ina bhucéid de réir hash seolta; spreagann `wake_one` an bucán ar fad, agus déanann na fanaithe eile sa bhucán a luachanna féin a sheiceáil arís sula bhfanann siad arís; ní chailleann seoltaí a bhfuil coinbhleacht orthu a n-éabhlóid.

Is tábla comhairde fanachta é `ShmParkTable<BUCKET>` atá suite ag barr an limistéir roinnte, agus aige `magic`, `region_hash` agus `wait_cnt_li`. Déantar é a thosú le `init_in_place(region_hash)`. I ngach focal bucáin, cuirtear an epoch rothraithe sna 16 bhits arda agus comhairde an epoch reatha sna 16 bhits íseal. Ar Windows, rothraítear 16 shiombail ainmnithe de réir `epoch & 15` le haghaidh fanachta idir phróisis; ní ghabhann seoltaí éagsúla sa bhucán céanna a chéile a n-éabhlóidí.

Naiscíonn `ShmParkCtx::new(table, base_addr)` an tábla fanachta le bunseoladh mapála na próise reatha; tiontaíonn `rel_offset` seoltaí adamhacha ina bhfaoiseamh laistigh den mhapáil. Ar Windows, coinníonn an comhthéacs seo láimhseálacha na siombailí ainmnithe a osclaíodh don fhanacht idir phróisis, agus déantar `CloseHandle` orthu go léir nuair a scriostar an comhthéacs; ní bhíonn taisce buan ar leibhéal na próise ann a thuilleadh.

### Fáinne cuimhne roinnte agus struchtúir leathanaigh

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Faighear an leagan iomlán in oibriú in `examples/shm_ring.rs`.

Ní mór bunseoladh an limistéir roinnte in `ShmSpscRing` agus `ShmMpscRing` a ailíneáil ar a laghad ar 128 bait; suiteáiltear `ShmRingHdr`, `ShmProducerLine` agus `ShmConsumerLine` ag faoiseamh 0, 128 agus 256 faoi seach. Caithfidh cineál na n-eilimintí sa dá fháinne a bheith `Copy`; caithfidh `ShmPagedSlab` a bheith `ShmPlain`, is é sin, cineál `Copy` gan padding ná pointéir, agus a bhfuil gach patrún bit bailí ann. Tá scálaithe agus táblaí curtha i bhfeidhm cheana féin. Úsáidtear `usize` agus `isize` leis an fhaoiseamh beartais céanna ag an dá thaobh; agus cuimhne roinnte idir ailtireachtaí éagsúla á n-úsáid, caithfear cineálacha le faoiseamh beartais seasta a úsáid ina n-áit.

Is féidir struchtúir saincheaptha le `#[repr(C)]` a chur i bhfeidhm go neamhspleách fad nach bhfuil padding i réimsí:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Tá na réimsí leagtha go dlúth gan padding, agus tá gach patrún bit bailí do na slánuimhreacha.
unsafe impl ShmPlain for Row {}
```

Cruthú agus nascadh:

- Filltear le `required_byte_len(cap)` an líon beacht bait.
- Tosaíonn `init_in_slice` i slice in-scríofa.
- Tosaíonn `unsafe init_raw` ar phointeoir mhapála bunaidh.
- Nascann `unsafe attach_raw` agus `unsafe attach_shm` an struchtúr le mapáil atá tosaithe cheana féin; glacann `attach_shm` `hio_trait::ShmRegion`.

Tugann `ShmSpscRing` ar fáil `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` agus `cap`. Tugann `ShmMpscRing` ar fáil `try_push`, `try_pop`, `len`, `is_empty` agus `cap`.

Scoileann fáinne SPSC staid an táirgeoir ó staid an tomhaltóra, rud atá oiriúnach d'úsáid fháinne amháin in aghaidh PID gach próise oibre. Glactar leis i bhfáinne MPSC go muiníonn na táirgeoirí as a chéile: má theipfeadh ar tháirgeoir tar éis `tail` a shealbhú ach sula bhfoilseoidh sé `slot.turn`, stopfaidh an tomhaltair ag an sliotán neamhiomlán sin.

Le `ShmPagedSlab<T: ShmPlain>`, roinntear sliotáin laistigh de limistéar réamh-mhapáilte seasta; tugann sé ar fáil `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` agus `for_each_live`.

Má theipfeadh ar an gclogadh i `update`, déantar an sliotán a aisghabháil go `TAG_LIVE` mar a bhí roimh an nuashonrú; ní athraítear an t-ábhar agus fanann an tsean-láimhseála bailí. Deisíonn sliotáin a roinneadh cheana féin na bits sa mhabhail a ndearnadh iad a ghlanadh go botúnta le `free` déanach.

Má theipfeadh ar an taobh scríbhneoireachta le linn `alloc` nó `update`, fanfaidh an sliotán go buan i staid scríbhneoireachta: teipfidh `free`, `update` agus `try_read_snapshot` uile air, agus ní roinnfear é arís. Tá teorainneacha thitim as a chéile ar thaobh an fháinne curtha i láthair i ndocu modúl `src/shm_ring.rs`; is é an pointe seo an taobh slab.

Cuirtear staid sliotáin in aghaidh le `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` agus `TAG_RETIRED`; nuair a shroicheann an ghlúin `SHM_GEN_MAX`, déantar iad a chur ar scor go buan. Pacáiltear `ShmHandle` le huimhir leathanaigh, uimhir sliotáin agus glúin; tugann sé ar fáil `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` agus `from_u64`.

Tá `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` agus `SlabFull` i `ShmError`. Is struchtúr ceannais slab ardfhoilsithe é `ShmSlabHdr`; ní dhíoltar struchtúir na sliotán go seachtrach.

## Mionsonraí meastóireachta feidhmíochta

${ ./bench/detail.md }
