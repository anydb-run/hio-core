# hio_queue

Comh-phàirtean an t-sreath gun ghlas agus cuimhne co-roinnte eadar-phròiseasan aig àm ruith hio. Tha e a' toirt seachad cearcall le crìoch, iomlaid le comas 1, sreath roinnte gun chrìoch, agus cearcallan is slab phàigheadh air mapadh cuimhne co-roinnte. Tha an taobh dùsaidh a' toirt seachad comharra trì-staid, dì-measgachadh mothachail air top-eòlas, feitheamh seòlta taobh a-staigh pròiseas, agus futex eadar-phròiseas agus dràibhear wait-on-address.

Chan eil an sreath fhèin a' cleachdadh ach obrachaidhean atamach; thèid stad agus dùsaidh a làimhseachadh tro ghairmean-siostaim àrd-ùrlair, agus air siostaman gun phrìomh-obrachadh feitheamh seòlta, thèid tilleadh gu clàr-bhagaichean chaochladairean-cumhachd taobh a-staigh pròiseas. Tha na cearcallan, na slotaichean aon-ghnèitheach agus na sreathan roinnte taobh a-staigh pròiseas uile a' tuiteam fo eadar-aghaidh `RawQueue`, agus chan fheum an roghnaiche no an loidsig feitheamh eadar-dhealachadh a dhèanamh eadar seòrsaichean sònraichte de shreath.

## Deuchainn coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Sgaradh loidhne-cachaidh: Tha `CachePad` air a cho-thaobhadh ri loidhne-cachaidh an ailtireachd targaid (128 bait air x86_64, aarch64, arm64ec agus powerpc64), agus tha cunntairean an riochdaire agus an luchd-leantainn air an sgaradh gu loidhnean eadar-dhealaichte gus brath-fhalsachd a sheachnadh.
- Cearcall le crìoch: Tha array nan slotaichean ann an `SpscRing`, `MpscRing` agus `MpmcRing` air a chur air dòigh a rèir comas loidsigeach; leigeas àireamhan-tic leasachadh an t-sleamhnainn aig deireadh gach cuairt a tha fhathast gun chleachdadh, agus chan eil an riochdaire a' leughadh cunntair an luchd-leantainn air a' phrìomh shlighe. Tha `SpscRing` agus `LazySpscRing` a' toirt taic do bharrachadh agus bhearradh ann am buidhnean, agus tha `MpscRing` a' toirt taic do bharrachadh ann am buidhnean; cha chuireas `LazySpscRing` cuimhne nan slotaichean ri chèile mus tèid a' chiad sgrìobhadh a dhèanamh.
- Iomlaid slota aon-ghnèitheach: Cleachdaidh `OneSpsc` aon slota agus facal-staid atamach, agus cleachdaidh `OneMpsc` agus `OneMpmc` dà shlot agus àireamhan-tic; tha an comas loidsigeach stèidhichte air 1, tha an stòras in-line agus chan eil cuimhne heap air a thoirt seachad.
- Sreath roinnte: Chan eil crìoch air comas `SpscSeg`, `MpscSeg` agus `MpmcSeg`; thathar a' cur teachdaireachdan ann am blocaichean, agus thèid blocaichean a chaidh a leughadh a-steach do phoileasgaidh ghlèidhte, gun ghairmean ath-aithriseach don neach-arrangachaidh ann an staid sheasmhach.

  Tha gach slota taobh a-staigh bloca air a chomharrachadh le staid `WRITE`, `READ` no `DESTROY`, agus glèidhidh an neach-leantainn mu dheireadh am bloca gu lèir.

  Cleachdaidh an riochdaire CAS gus àireamh-tic a ghlacadh; nuair a ghlacas an riochdaire an t-slot as fhaide air adhart a tha rim faighinn taobh a-staigh bloca, cuiridh e am bloca a leanas an sàs mus sgrìobh e an luach, agus mar sin cha tèid an neach-leantainn thairis air bloca a chaidh a ghlèidheadh nuair a bhios e a' lorg am bloca a leanas.

  Chan eil luchd-leantainn `MpscSeg` a' leughadh ach slotaichean a chaidh fhoillseachadh; bidh luchd-leantainn `MpmcSeg` an toiseach a' glacadh àireamh-tic agus an uair sin a' feitheamh gus am bi an riochdaire co-fhreagarrach air an luach a sgrìobhadh.

  Tha `MpmcShardSeg` eile airson MPMC gun chrìoch, air a roinn a rèir snàithleanan an riochdaire: tha gach slighe na sreath roinnte neo-eisimeileach le làn phròtacal glèidhidh aice fhèin; chan eil riochdairean no luchd-leantainn a' farpais tuilleadh air an aon loidhne àireamhan-tic, agus chan eil luchd-leantainn a' sgrùdadh ach na slighean a chaidh a chleachdadh a rèir bitmap `used`.

  Thèid slighean a chur ri chèile a rèir feumalachd, agus cha chum gach slighe ach beagan bhlocaichean glèidhte; cha tèid blocaichean teachdaireachd a thoirt seachad air slighean nach eil air an cleachdadh.
- Comharra dùsaidh: Cumaidh `AwakeFlag` trì staid — `IDLE`, `NOTIFIED` agus `AWAKE`; ma tha an targaid air dùsgadh mar-thà, tilleas `mark_notified` sa bhad; ma lorgas e dùsaidh eile fhathast air an t-slighe, feitheas e an toiseach gus an tèid an glacadh a dhearbhadh; ma thèid a tharraing air ais, glacas e às ùr agus cuiridh e gairm-siostaim air bhog; thèid `reset_to_idle` a chleachdadh gus farpais airson tilleadh agus cadal, agus gus dùsaidh a chaidh a chall a sheachnadh.
- Geata-cadail aonaichte: Tha `SleepGate` a' cur staid smachd-gheata, lìonadh loidhne-cachaidh agus `light_barrier` / `heavy_barrier` còmhla ann an aon àite, airson co-roinn eadar an roghnaiche, prìomh chòd an t-siostaim agus lùp UI. Tha na staidean `IDLE`, `ARMED`, `PENDING` agus `SIGNALED`: an dèidh glacadh, stadaidh e an toiseach aig `PENDING`; cha tèid a chur gu `SIGNALED` ach ma thèid an dùsaidh a dhèanamh gu soirbheachail; ma thèid e mì-fhortanach, tilleas e gu `ARMED`. Mar sin, ma chì e glacadh air an t-slighe, feitheas e gus an tèid a dhearbhadh, seach gabhail ri dùsaidh nach deach a lìbhrigeadh mar chomharradh air an deach fios a thoirt. Nuair a thèid dùsaidh a dhèanamh mì-fhortanach, thèid bit `NOTIFIED` `AwakeFlag` a tharraing air ais, agus mar sin cha chuireas an ath feuchainn bacadh air fhèin leis a' chomharra bho an turas roimhe.
- Iomlaid aon-ùine: Cleachdaidh `oneshot` aon `fetch_or` gus an luach fhoillseachadh agus dùsaidh a dhèanamh, agus faodaidh an neach-gabhail a thoirt le aon leughadh; thathar a' stòradh waker-asynchronous gu in-line, agus chan eilear gan clonadh a-rithist nuair a thèid an sgrùdadh gu cianail; tha e a' toirt taic do sgrùdadh asynchronach, gabhail gun bhacadh, canceladh air an taobh gabhail agus dùnadh stèidhichte air drop.
- Dì-measgachadh agus stad: Bidh `Backoff` agus `BackoffCfg` a' gluasad air adhart a rèir dà ìre de bhuidseat — spinn agus leigeil seachad; thèid luachan bunaiteach a thaghadh a rèir an ailtireachd agus àireamh nam CPU a tha rim faighinn, agus faodar `set_cfg` a chleachdadh gus an rèiteachadh coitcheann a chur an àite. Tha am modail `park` a' toirt seachad `wait`, `wait_timeout`, `wake_one` agus `wake_all` taobh a-staigh pròiseas, agus `Doorbell` le barrier neo-cho-chothromach co-fhreagarrach.
- Eadar-aghaidh sreath tùsail: Tha `RawQueue` a' aonachadh gairmean airson barrachadh, bearradh, faighneachd air fad agus comas; cleachdaidh `RawSelectQueue` `try_select` gus token a thoirt agus `read_token` gus eileamaidean a ghluasad; bidh co-dhùnadh MPMC a' glacadh slota aig ìre an roghainn.
- Thèid fingerprint structair ceann cuimhne co-roinnte obrachadh a-mach le FNV-1a ionadail; chan eil na cearcallan agus na slab co-roinnte a' cleachdadh leabharlann hasha; chan eil `ihash` air a chleachdadh ach airson cache clàr feitheamh nan semaphore ainmichte air Windows.
- Feitheamh eadar-phròiseas: Tha `OsSharedPark` a' coileanadh `SharedPark` bho [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); air macOS, cleachdaidh e `os_sync_wait_on_address`, agus air Linux, cleachdaidh e `FUTEX_WAIT_BITSET` le crìoch-ama clog monotonach. Tha `ShmParkTable` agus `ShmParkCtx` a' cur clàr cunntais feitheamh ann am mapadh co-roinnte agus ag obrachadh a-mach na h-atharrachaidhean a rèir bunaite-mapaidh.
- Cearcallan agus slab cuimhne co-roinnte: Tha `ShmSpscRing` agus `ShmMpscRing` a' riochdachadh nan comharran-stiùiridh a-staigh mar atharrachaidhean bait a rèir bunaite-mapaidh, agus mar sin faodar an cur ri chèile aig seòlta firtuail eadar-dhealaichte ann am pròiseasan eadar-dhealaichte; tha `ShmPagedSlab` a' toirt seachad leughadh snapshot le duilleagan stèidhichte, bitmap agus seqlock ginealaich.

## Smachd air feartan

- `default`: Cuiridh e `std` agus `shm` air dòigh còmhla.
- `std`: Cuiridh e `hio_trait/std`, `thiserror?/std`, `libc` agus, airson amasan Windows a-mhàin, `ihash` air dòigh cuideachd. A bharrachd air sin, thèid feitheamh seòlta taobh a-staigh pròiseas agus doorbell (`park`, `Doorbell`, `OsSharedPark`), iomlaid aon-ùine `oneshot`, tionndadh `ShmError` gu `std::io::Error`, agus rèiteachadh dì-measgachaidh a lorgadh a rèir àireamh nam CPU a chur ris; air Windows, cleachdaidh cache clàr feitheamh nan semaphore ainmichte `ihash`.
- `shm`: A' toirt a-steach `thiserror`. Ùr `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` is `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: A' cur air dòigh `std` gu h-èifeachd. Àireamhairichean ùra airson maill aig an t-snàithlean agus leughaidhean inflight (`spin_stat::Stats`, `take` is `record_*`), gus an urrainn do dh'innealan tomhais crìoch-ràinig a chur ri snàithleanan; tha àireamhairichean taghadh ann an `hio_chan::spin_stat`. Dhùisgte gu dìonail, nuair a tha e fosgailte bidh beagan àireachan a bharrachd ann gach ceum maill.

Nuair a tha `std` dùinte (`--no-default-features`) tha am pacaid gu lèir air a chompàil le `#![no_std]` + `alloc`: tha cearcallan taobh a-staigh phròiseis, cuairtean sàil aon-sgoth, cuairtean dàimh, `Backoff`, `AwakeFlag` is `ShmParkTable`/`ShmParkCtx` fhathaidh ri fhaighinn, bidh ìre maill a' sìneadh a' dol tarsainn gu `core::hint::spin_loop()`, bidh fàinne fàinnse a' dol tron `fence` gniomhaich fìor; `park`, `Doorbell`, `OsSharedPark` is tionndadh `std::io::Error` air an toirt air falbh. Ma dhùineas `shm` fhathast, bidh cearcallan cuimhne-roinn, slab fheàrainn cuimhne-roinn, `ShmError` is eisireadh `thiserror` air an toirt air falbh, agus chan eil `std`, `libc` is `windows-sys` anns an fhoinneag eisireadh.

## Sgeama faidhle

Chan eil ach gnàthachaidhean a tha air an toirt iomradh le slighe bhon taobh a-muigh a' cumail `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); tha mòdulan eile prìobhaideach, agus tha eileamaidean foillseachaidh air an toirt a-mach gu fìor-thoisg bho shgaradh a' chrate.

- `src/lib.rs`: dearbhadh mòdulan, smachd inbhean is foillseachadh foillseach.
- `src/raw.rs`: `RawQueue` is trait `RawSelectQueue`.
- `src/pad.rs`: pacadh cothromachaidh loidhne chumhaich `CachePad`.
- `src/lap.rs`: àireamhaidh tiocaid is mapadh slotan airson cearcallan crìochail.
- `src/heap.rs`: lughdachadh gràndaidh an stòca fo glibc, gus nach bi `malloc_trim` a' nochdadh gach turas a dh'fhuireas tuair.
- `src/shm_util.rs`: cuideachadh cothromachadh, obrachadh leabharlaidh is dearbhadh crìochan airson roinn roinne.
- `src/spsc_ring.rs`: cearcall crìochail SPSC is eadar-ghnìomh saoil.
- `src/mpsc_ring.rs`: cearcall crìochail MPSC.
- `src/mpmc_ring.rs`: cearcall crìochail MPMC.
- `src/turn_ring.rs`: cearcall tiocaid co-roinneil eadar `MpscRing` is `MpmcRing`, teip inntleachdach, chan eil e air a chur a-mach.
- `src/seg_spare.rs`: pasgan bhloc ris an roinn `SparePool` is pròtacal bloc `SpareBlock` airson cuairtean dàimh, teipan inntleachdail.
- `src/one.rs`: cuairtean SPSC, MPSC, MPMC le còmh 1.
- `src/seg_spsc.rs`: cearcall dàimh SPSC gun chrìoch.
- `src/seg_mpsc.rs`: cearcall dàimh MPSC gun chrìoch, aon chead tiocaid, FIFO cruinneach eadar gnàthadairean.
- `src/seg_shard.rs`: meacanaig sglat co-roinneil eadar cuairtean dàimh MPSC is MPMC: cache sathairne snàithlean, àrach dàimh, farais a' chiad àrach, ath-tharraing blocan ris an roinn, scan bitmap is sgrios (inbhe `std`).
- `src/seg_mpsc_shard.rs`: eadar-ghnìomh sgileach aig gach neach-gnàthachaidh snàithlean airson cearcall dàimh MPSC gun chrìoch, aon `MpscSeg` neo-eisimeileach gach sglat, FIFO a-staigh an t-snàithlean aon, gun òrdugh eadar snàithleanan (inbhe `std`).
- `src/seg_mpmc.rs`: cearcall dàimh MPMC gun chrìoch, aon chead tiocaid, FIFO cruinneach eadar gnàthadairean.
- `src/seg_mpmc_shard.rs`: eadar-ghnìomh sgileach aig gach neach-gnàthachaidh snàithlean airson cearcall dàimh MPMC gun chrìoch, aon `MpmcSeg` neo-eisimeileach gach sglat, bidh luchd-còrd a' sgana gach sglat; FIFO a-staigh an t-snàithlean aon, gun òrdugh eadar snàithleanan (inbhe `std`).
- `src/awake.rs`: comharra boghais trì-shuidheachaidh.
- `src/sleep_gate.rs`: geata cise `SleepGate`, a' gabhail a-steach staid aithnichte-in-flight `PENDING`.
- `src/oneshot.rs`: làimhseachadh aon-uair luach aon `OneshotTx`, `OneshotRx` is `oneshot` (inbhe `std`).
- `src/backoff.rs`: maill cearcallach is a' sìneadh a-mach.
- `src/park.rs`: feitheamh, boghais is cloch airson seòlaidhean taobh a-staigh phròiseis (inbhe `std`).
- `src/barrier.rs`: fàinne fàinnse fo chrìoch boghais, ann an ceithir buidhnean.
  - Pàireadh neo-shimmetric: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Nuair a chlàraicheas Linux `membarrier` luath, tha an t-slighe teth gun fhàinne gniomhaich, bidh Windows a' dol tro `compiler_fence` is `FlushProcessWriteBuffers` air slighe fhuar; aithisgeas `light_barrier_free` an eil leathad saor a' choimpiùir a' ciallachadh gun fhàinne gniomhaich, gus an urrainn do chuir thu eadar dà phròtacal.
  - SC simmetric: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Cuideachadh sgrùdaidh às deidh RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Fàinne fàinne seisean: `park_fence`.
- `src/park_shared.rs`: tiogair `SharedPark` eadar-phròiseis (inbhe `std`) is clàr feitheimh roinnte gan faighinn gun `std`.
- `src/shm_ring.rs`: cearcallan cuimhne-roinn SPSC is MPSC (inbhe `shm`).
- `src/shm_slab.rs`: slab fheàrainn cuimhne-roinn (inbhe `shm`).
- `src/spin_stat.rs`: àireamhairichean maill aig an t-snàithlean is leughaidhean inflight (inbhe `spin-stats`).
- `src/error.rs`: `ShmError` (inbhe `shm`).

## Cleachdadh is eadar-aghaidh

Tha fàinnean, slaoidan-aon is cuairtean roinneilte taobh a-staigh pròiseis uile a' cur an cèill `hio_queue::RawQueue`. Tha dòighean bruth is toir a-mach air na crìochnaichean uile `unsafe`: feumaidh an gairmeadair a bhith a' dèanamh cinnteach nach eil ach an àireamh ceadaichte de phròiseasaichean is aitich air gach cuairt — SPSC aon phròiseasaiche aon aitiche, MPSC iomadh pròiseasaiche aon aitiche, MPMC sam bith. 'S e cuarsaichean leugh-a-mhàin a th' ann an `len`, `cap`, `is_empty` is `is_full`, is urrainn an cur an còmhdhail gu sàbhailte. Tha `MultiProducer` is `MultiConsumer` a' comharrachadh cuairtean a ceadaicheas iomadh pròiseasaiche no aitiche; tha slighean àrd-ìre a' cur cuingeachadh air clòin nan làmh-crìochnachan a rèir sin. Chan eil `LazySpscRing` ach `RawQueue` a' cur an cèill; tha fàinnean cuingichte eile, cuairtean aon-slaoid is cuairtean roinneilte a' cur an cèill `RawSelectQueue` cuideachd, airson an roghnaiche dà-ìre fhaighinn.

### Fàinnean cuingichte

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFAIDH: Is e pròiseasaiche is aitiche a-mhàin a th' anns an eisimpleir seo.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Faighibhear dreach slàn ruithile ann an `examples/queue_basic.rs` (a' sealltainn lìonadh aon-slaoid is cuairtean roinneilte cuideachd).

Cruthaicheas `SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` is `MpmcRing::new(cap)` cuairtean le comas-loidhneach `cap`.

Seirbheis `SpscRing` is `LazySpscRing` `unsafe push_batch` is `unsafe pop_batch`; seirbheis `MpscRing` `unsafe pop_batch` (feumaidh an gairmeadair a bhith na aitiche a-mhàin). Nuair a bheir dùinteach-mapadh SPSC `unsafe pop_batch_mapped` fàbhar, tha cuarsaiche an aitiche a' dol air adhart fhathast; chan eil an slaoid a chaidh a thoirt a-mach air a leughadh a-rithist; chan fhaighear gairt air ais chun an fàinne choimeasgaidh aig an dùinteach-mapadh. Chan eil `LazySpscRing` a' ro-innse barrd slaoidan mus tèid an sgrìobhadh ciad uair; is e `is_allocated` a bheireas fios dhan staid sin.

Roinn `MpscRing` is `MpmcRing` fàinne-thoise a-staigh `TurnRing`; lorgar an slaoid a rèir an toiseach, foillseachar an eileamaid le stèam-facla `Release` aig an slaoid le sgàthanan neo-chothromach (sgàthan saoil don phròiseasaiche, sgàthan trom dhan taobh-phàrcadh), a' pàireadh le sgrùdadh cuairt-fhala air an roghnaiche; chan eil taobh-aitich `MpscRing` ach a' sgrìobhadh a' fhacail-chachaidh fhèin, gun CAS.

### Lìonadh aon-slaoid is cuairtean roinneilte

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFAIDH: Is e pròiseasaiche is aitiche a-mhàin a th' anns an eisimpleir seo.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

Chan gabh `OneSpsc::new()`, `OneMpsc::new()` is `OneMpmc::new()` comas; tha an comas-loidhneach stèidhichte aig 1, is tha an staid is an slaoid a-steach don structar.

Cruthaicheas `SpscSeg::new()`, `MpscSeg::new()` is `MpmcSeg::new()` cuairtean gun chrìoch. Chan eil `push` a' tilleadh teip, ach 's e `unsafe` a th' ann; feumaidh an gairmeadair a bhith na phròiseasaiche a-mhàin. Feumaidh `try_pop` a bhith na aitiche a-mhàin cuideachd. Solaisicheas `trim_spare` blocaichean san linn-bacaig is tilleidh an àireamh.

### Fosgachadh, tilgeadh air ais is pàrcadh

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Seirbheiseach: ma tha an targaid fosgailte, tillidh true gun gairt-siostam; ma tha fosgachadh san raon nach deach a shuidheachadh, tòisich gairt-siostam fhèin
let already_awake = flag.mark_notified();
// Lùib an targaid: foillseach IDLE, till a bheil fosgachadh a' farpais ann
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Faighibhear dreach slàn ruithile ann an `examples/wake_backoff.rs`.

Tilleas `new` aig `AwakeFlag` staid `AWAKE`; glanaidh `set_awake` fiosan anndeachd, is foillsich `reset_to_idle` `IDLE` mus tèid a chur a' cadal. Tapaidh `mark_notified` an fosgachadh is bheir e fios an robh gairt-siostam riatanach an turas seo: ma tha an targaid fosgailte, tillidh e fìor; nuair nach eil ach bit `NOTIFIED` ann, 's e sin a th' ann gu bheil gairt sheirbheiseach eile fhathast san raon — snùgaidh gu cuingichte is seachaidh feitheamh air a shuidheachadh; ma thionndaidh an targaid gu `AWAKE`, ghabhar ris gu bheil e air a lìbhrigeadh; ma thèid an seilbh a tharraing air ais, gabhail a-rithist is till brèagha, is tòisichidh an gairmeadair gairt-siostam.

Mìnich `BackoffCfg::new(spin_limit, yield_limit)` an mearachd; bidh `Backoff::new` a' cleachdadh an tagraidh chruinneil làithreach, `with_cfg` a' cleachdadh tagradh soilleir, `with_profile` a' gabhail doimhneachdan snùgaidh is seachaid a chaidh aithris bho `HardwareProfile`, is `for_selector_wait` airson feitheamh stadach an roghnaich. Adhartas `spin`, `snooze`, `yield_now` an t-searbhag, bheir `is_done` fios gu bheil an mearachd crìochnaichte, is `reset` a' tòiseachadh a-rithist. Còmhaich `set_cfg` an tagradh ìre-pròiseis, is till `active_cfg` an tagradh èifeachdach.

Obraichidh `wait`, `wait_timeout`, `wake_one` is `wake_all` sa mhoilear `hio_queue::park` air `AtomicU32`. Seirbheis `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` is `park_until`.

### Eadar-aghaidh chuar tùsail

Mìnich `RawQueue` `Item` is `IS_BOUNDED`, is seirbheis na dòighean a leanas:

- `unsafe try_push_ptr`: gluais eileamaid bho gheàrr; nuair a bhios e soirbheachail, ghluaisear an seilbh gu an cuairt.
- `unsafe try_push`, `unsafe try_push_one`: brùth a rèir luach, till an luach tùsail air teip; feumaidh an gairmeadair a bhith am pròiseasaiche a cheadaicheas an cuairt. Sgrùdaich `try_push_one` aon uair a-mhàin: ma tha am fàinne làn, teip sa bhad, chan eil an snùgadail-còrd fàinne-làn an seirbheiseach stadach a' ruith, airson cur neo-shoncronach is `try_send` smachd fhaighinn air an mhearachd atharrachaidh fhèin.
- `unsafe try_pop`, `unsafe try_pop_final`: toir a-mach eileamaid; feumaidh an gairmeadair a bhith am pàirtì a cheadaicheas an cuairt, is an dara cuid airson slighean-feitheamh is -roghainn ath-sgrùdadh.
- `len`, `cap`, `is_empty`, `is_full`: faighneachd dhan fhaid is don chomas; is e `None` a thilleas `cap` cuairt gun chrìoch.

Cuir `RawSelectQueue` `Token` is `CLAIM_ON_SELECT` ris, is seirbheis:

- `unsafe try_select`: feuch ris an eileamaid leughail a-muigh eile a roghnachadh is an toiseach a thilleadh; ma tha `CLAIM_ON_SELECT` true, gabh an slaoid aig an aon àm.
- `unsafe read_token`: toir a-mach an eileamaid a rèir an toisich.
- `unsafe drop_token`: a' leigeil air falbh an token slot nach deach a leughadh; feumar a ghairm nuair a tha `CLAIM_ON_SELECT` fìor.

Tha `CLAIM_ON_SELECT` fìor aig `MpmcRing`, `OneMpmc`, `MpmcSeg` agus `MpmcShardSeg`, agus brèag aig na giùlanachaidhean eile.

Tha `CachePad<T>` a' co-thaobhadh luachan ri loidhnichean cache; cruthaichear e le `CachePad::new`, agus tha na raointean fosgailte a' giùlan nan luachan a-staigh gu dìreach.

### Fuirich eadar-phròiseactan

Tha `OsSharedPark` a' giùlanachadh `wait_u32`, `wake_one` agus `wake_all` bho `hio_trait::SharedPark`. Air macOS, thathar a' cleachdadh `dlsym` gus `os_sync_wait_on_address` a lorg; air Linux, thathar a' cleachdadh `FUTEX_WAIT_BITSET` còmhla ri crìoch-àm a' chloig monotonach; ann am Miri, thathar a' cleachdadh clàr taobh a-staigh a' phròiseict; air siostaman eile, thathar a' tilleadh `Unsupported`. Tha an clàr taobh a-staigh a' phròiseict a' roinn chuibhreannan a rèir hasa an t-seòlaidh; bidh `wake_one` a' dùsgadh a' chuibhreann gu lèir, agus bidh feadhainn eile a tha a' feitheamh sa chuibhreann a' sgrùdadh an luachan fhèin agus a' fuireach a-rithist. Cha tèid dùsgadh a chall air seòlaidhean a bhios a' bualadh a chèile.

`ShmParkTable<BUCKET>` 's e clàr cunntais-fuirich a tha suidhichte aig ceann an raoin cho-roinnte, aig a bheil `magic`, `region_hash` agus `wait_cnt_li`. Nì `init_in_place(region_hash)` an t-àrachas. Ann am faclan gach cuibhreann, thathar a' cur an epoch a tha a' tionndadh anns na 16 bhìodh àrda agus cunntas-fuirich an epoch làithreach anns na 16 bhìodh ìosal. Airson fuireach eadar-phròiseactan air Windows, thathar a' tionndadh 16 comharran le ainm a rèir `epoch & 15`; cha ghabh seòlaidhean eadar-dhealaichte taobh a-staigh an aon chuibhreann dùsgadh bho chèile.

Ceanglaicheas `ShmParkCtx::new(table, base_addr)` an clàr-fuirich ri bunaiteas-mapaichte a' phròiseict làithrich; tionndaidheas `rel_offset` seòlaidhean atamach gu suidheachaidhean taobh a-staigh a' mhapa. Air Windows, cumaidh an co-theacsa seo làimhseachaidhean nan comharran le ainm a chaidh fhosgladh airson fuireach eadar-phròiseactan, agus cuiridh e `CloseHandle` orra uile nuair a thèid an co-theacsa a sgrios; cha bhi tasgadh maireannach aig ìre a' phròiseict tuilleadh.

### Fàinne cuimhne cho-roinnte agus structaran pàigheadh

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

Chithear an dreach iomlan a ghabhas ruith ann an `examples/shm_ring.rs`.

Feumar bunaiteas an raoin cho-roinnte aig `ShmSpscRing` agus `ShmMpscRing` a cho-thaobhadh ri co-dhiù 128 bhìodh; tha `ShmRingHdr`, `ShmProducerLine` agus `ShmConsumerLine` aig suidheachaidhean 0, 128 agus 256 fa leth. Feumaidh seòrsaichean nam buadhan anns an dà fhàinne `Copy` a ghabhail; feumaidh `ShmPagedSlab` `ShmPlain` a ghabhail, is e sin seòrsa `Copy` gun padding, gun phuingirean agus aig a bheil gach pàtran bhìodh dligheach. Tha scalaran agus arrayan air an giùlanachadh mar-thà. Cleachdaidh `usize` agus `isize` an aon leud-fhaclaidh air an dà thaobh; nuair a thèid an co-roinn eadar ailtireachdan eadar-dhealaichte, feumar seòrsaichean le leud stèidhichte a chleachdadh an àite.

Faodar structaran a tha air an sònraichte le `#[repr(C)]` a ghiùlanachadh leat fhèin ma tha na raointean gun padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SÀBHAILTEACHD: Tha na raointean air an cur dlùth gun padding, agus tha pàtrain bhìodh nan integer uile dligheach.
unsafe impl ShmPlain for Row {}
```

Cruthachadh agus ceangal:

- Tilleidh `required_byte_len(cap)` an àireamh dhìreach de bhìodhan.
- Nì `init_in_slice` àrachas taobh a-staigh slice a ghabhas sgrìobhadh.
- Nì `unsafe init_raw` àrachas air poitear tùsail a tha air a mhapaadh.
- Ceanglaicheas `unsafe attach_raw` agus `unsafe attach_shm` ri mapaichean a chaidh àrach mar-thà; ghabhaidh `attach_shm` `hio_trait::ShmRegion`.

Tairbhe `ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` agus `cap`. Tairbhe `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty` agus `cap`.

Tha fàinne SPSC a' sgaradh staid a' riochdaire agus a' ghlacair, agus tha e freagarrach airson aon fhàinne a chleachdadh airson PID gach pròiseict-obrach. Tha fàinne MPSC a' gabhail ris gu bheil earbsa eadar na riochdairean: ma thuiteas riochdaire às a chèile às dèidh dha `tail` a ghlacadh ach mus foillsich e `slot.turn`, fuirichidh an glacadair aig an t-slot neo-chrìochnaichte sin.

Sgrios `ShmPagedSlab<T: ShmPlain>` slotan taobh a-staigh raon stèidhichte a chaidh a mhapaadh ro làimh, agus tairbhe e `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` agus `for_each_live`.

Nuair a bhios panic ann am blàth-chliù `update`, thèid an slot a thoirt air ais gu staid `TAG_LIVE` ro an ùrachadh; cha tèid an luchd a sgrìobhadh agus cumaidh an seann làimhseachadh air a bhith dligheach. Thèid na bìodhan sa bhìodam a chaidh a shoilleireachadh gu mearachdach le `free` fadalach a chàradh anns na slotan a chaidh a sgrios mar-thà.

Ma thuiteas an taobh-sgrìobhaidh às a chèile ann am meadhan `alloc` no `update`, fuirichidh an slot sin gu maireannach ann an staid-sgrìobhaidh: cha bhi `free`, `update` no `try_read_snapshot` comasach air, agus cha tèid a sgrios a-rithist. Tha crìochan-tuiteam an taobh-fàinne air an sgrìobhadh ann am docs modail `src/shm_ring.rs`; is e seo an taobh slab.

Tha staid nan slot air a comharrachadh le `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` agus `TAG_RETIRED`; nuair a ruigeas an ginealach `SHM_GEN_MAX`, thèid an slot a chur dhan dreuchd-às-ùrlair gu maireannach. Pacaidh `ShmHandle` àireamh-pàirce, àireamh-slot agus ginealach, agus tairbhe e `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` agus `from_u64`.

Gabhaidh `ShmError` a-steach `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` agus `SlabFull`. 'S e structar ceann-slàbh air a thoirt a-mach a tha `ShmSlabHdr`; chan eil structaran nan slot air an toirt a-mach don taobh a-muigh.

## Mion-fhiosrachadh measaidh coileanaidh

${ ./bench/detail.md }
