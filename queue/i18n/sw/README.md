# hio_queue

Vipande vya safu isiyo na kufulu na kumbukumbu inayoshirikiwa kati ya michakato katika hio wakati wa uendeshaji. Vinatoa pete yenye ukomo, uhamishaji wenye uwezo wa 1, safu zilizogawanywa zisizo na ukomo, pamoja na pete na slab za kuruka kurasa kwenye ramani za kumbukumbu inayoshirikiwa. Upande wa kuamsha unatoa alama za hali tatu, kujiepusha kuzingatia topolojia, kusubiri kwa anwani ndani ya mchakato, na muinjili wa futex pamoja na wait-on-address kati ya michakato.

Safu zenyewe hutumia tu operesheni za atomiki; kusimama na kuamsha hutumia miito ya mfumo ya jukwaa, na kwenye mifumo isiyokuwa na primitivi za kusubiri kwa anwani, hudumu kwa kutumia jedwali la vifaa vya masharti ndani ya mchakato. Pete, safu za nafasi moja na safu zilizogawanywa ndani ya mchakato zote hupatikana kupitia kiolesura cha `RawQueue`, hivyo chaguzi na mantiki ya kusubiri hazihitaji kutofautisha aina mahususi ya safu.

## Tathmini ya utendaji

${ ./bench.md }

## Sifa kuu

- Uatili wa mistari ya kashé: `CachePad` huendana na mstari wa kashé wa usanifu lengwa (x86_64, aarch64, arm64ec, powerpc64 hutumia baiti 128), huku kureta za uzalishaji na matumizi zikawekwa kwenye mistari tofauti ili kuepuka uashiriki bandia.
- Pete zenye ukomo: Array za nafasi za `SpscRing`, `MpscRing` na `MpmcRing` huandaliwa kulingana na uwezo wa kimantiki; namba za tiketi huzuria sehemu zisizotumiwa mwishoni mwa kila mzunguko, na uzalishaji katika njia ya haraka hausomi kureta ya matumizi. `SpscRing` na `LazySpscRing` huunga mkono kuingiza na kutoa kwa wingi, huku `MpscRing` ikiunga mkono kutoa kwa wingi; `LazySpscRing` haigawaji kumbukumbu ya nafasi kabla ya kuandika kwa mara ya kwanza.
- Uhamishaji wa nafasi moja: `OneSpsc` hutumia nafasi moja na neno la hali la atomiki, huku `OneMpsc` na `OneMpmc` zikitumia nafasi mbili na namba za tiketi; uwezo wa kimantiki umeimarishwa kuwa 1, hifadhi ni ya ndani na hakuna kumbukumbu ya heap inayogawanywa.
- Safu zilizogawanywa: `SpscSeg`, `MpscSeg` na `MpmcSeg` hazina ukomo wa uwezo; ujumbe huandaliwa katika bloku, na bloku zilizosomwa huingia kwenye hifadhi ya akiba, hivyo katika hali thabiti haitumii tena kaita ya ugawaji mara kwa mara.

  Kila nafasi ndani ya bloku huwa na hali za `WRITE`, `READ` na `DESTROY`, na bloku yote hurejeshwa na msomaji wa mwisho.

  Uzalishaji hutumia CAS kuchukua namba za tiketi; uzalishaji unaochukua nafasi ya mwisho inayopatikana ndani ya bloku huweka bloku inayofuata kabla ya kuandika thamani, ili mtumiaji asipite bloku iliyorejeshwa alipokutafuta inayofuata.

  Watumiaji wa `MpscSeg` husoma tu nafasi zilizotolewa; watumiaji wa `MpmcSeg` huchukua namba za tiketi kwanza, kisha husubiri uzalishaji husika uandike thamani.

  MPMC isiyo na ukomo pia ina `MpmcShardSeg` iliyotenganishwa kwa kila uti wa uzalishaji: kila njia ni safu iliyogawanywa iliyojitenga, yenye utaratibu wake wote wa urejeshaji; uzalishaji na watumiaji hashindani tena kwenye mstari mmoja wa namba za tiketi, na watumiaji hutumia ramani ya bit `used` kusanya tu njia zilizotumiwa.

  Njia huwekwa kadiri inavyohitajika, na kila moja huhifadhi tu bloku chache za akiba; njia zisizotumiwa hazigawii bloku za ujumbe.
- Alama za kuamsha: `AwakeFlag` hudumisha hali tatu—`IDLE`, `NOTIFIED` na `AWAKE`; `mark_notified` hurudisha moja kwa moja ikiwa lengo tayari limeamka, na ikiwa inaona kuwa kuamsha kwa mtu mwingine bado kuko njiani, hushikilia kwanza hadi uchukuzi utakapokamilika; ikiwa kunarejeshwa, huchukua tena na kuanzisha mlio wa mfumo. `reset_to_idle` hushindana na kuamsha ili kurudi katika hali ya utulivu, na hivyo kuepuka kupoteza maamsho.
- Daraja moja la usingizi: `SleepGate` hujumuisha hali ya udhibiti wa mlango, ujazo wa mstari wa kashé na jozi ya `light_barrier` / `heavy_barrier` mahali pamoja, ili itumiwe na chaguzi, kiini cha uendeshaji na mzunguko wa UI. Hali ni `IDLE`, `ARMED`, `PENDING` na `SIGNALED`: baada ya kuchukua, hali huanza kwenye `PENDING`; ikiwa kuamsha kumefanikiwa, huwekwa kwenye `SIGNALED`; ikiwa kumeshindwa, hurudi kwenye `ARMED`. Kwa hiyo, upande unaona uchukuzi ulio kwenye njia hushikilia hadi utakapokamilika, badala ya kuchukulia kuamsha kvisingekufika kuwa tayari kumeripotiwa. `AwakeFlag` hurejesha bit ya `NOTIFIED` ikiwa kuamsha kumeshindwa, ili jaribio linalofuata lisizuiliwe na alama yake ya awali.
- Uhamishaji wa mara moja: `oneshot` hutumia `fetch_or` mara moja kutolea thamani na kuamsha, huku upande wa kupokea ukichukua thamani kwa usomaji mmoja; waker wa kisasa huhifadhiwa ndani, na uchunguzi mara kwa mara haurejei kuiga upya; unauunga mkono uchunguzi wa kisasa, ukupokea usiobanwa, kughairiwa na upande wa kupokea, pamoja na kufungwa kutokana na drop.
- Kujiepusha na kusimama: `Backoff` na `BackoffCfg` huanza kwa bajeti ya ngazi mbili—kuzunguka na kutoa nafasi—na thamani zake za kawaida huchaguliwa kulingana na usanifu na idadi ya CPU zinazopatikana; `set_cfg` inaweza kufuta usanifu wa jumla. Moduli ya `park` inatoa `wait`, `wait_timeout`, `wake_one` na `wake_all` ndani ya mchakato, pamoja na `Doorbell` yenye vizuizi visivyo sawa vinavyolingana.
- Kiolesura cha awali cha safu: `RawQueue` hujumuisha kuingiza, kutoa, kulinga urefu na kulinga uwezo; `RawSelectQueue` hutumia `try_select` kuchukua tokeni na `read_token` kusogeza vipengele, huku utekelezaji wa MPMC ukichukua nafasi katika hatua ya kuchagua.
- Fingerprindi ya mpangilio wa kichwa cha kumbukumbu inayoshirikiwa huhesabiwa kwa FNV-1a ya ndani; pete na slab zinazoshirikiwa hazitumii maktaba ya hashing; `ihash` hutumiwa tu kwa hifadhi ya jedwali la kusubiri kwa semaforu zenye majina kwenye Windows.
- Kusubiri kati ya michakato: `OsSharedPark` hutekeleza `SharedPark` ya [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS hutumia `os_sync_wait_on_address`, huku Linux ikitumia `FUTEX_WAIT_BITSET` pamoja na muda wa mwisho wa saa ya monotoni. `ShmParkTable` na `ShmParkCtx` huweka jedwali la hesabu ya kusubiri kwenye ramani inayoshirikiwa, na kuhesabu ofseti kulingana na anwani ya msingi ya ramani.
- Pete na slab za kumbukumbu inayoshirikiwa: `ShmSpscRing` na `ShmMpscRing` huwakilisha kureta zake za ndani kama ofseti za baiti kutoka kwa anwani ya msingi ya ramani, hivyo zinaweza kuambatishwa kwenye anwani tofauti za virtuali katika michakato tofauti; `ShmPagedSlab` hutumia ukurasa wenye ukubwa thabiti, ramani ya bit na seqlock ya vizazi kutoa usomaji wa picha ya muda.

## Udhibiti wa sifa

- `default`: Huwasha `std` na `shm` kwa pamoja.
- `std`: Pia huwasha `hio_trait/std`, `thiserror?/std`, `libc` na (kwa malengo ya Windows pekee) `ihash`. Huongeza kusubiri kwa anwani ndani ya mchakato na daraja (`park`, `Doorbell`, `OsSharedPark`), uhamishaji wa mara moja wa `oneshot`, ubadilishaji wa `ShmError` kuwa `std::io::Error`, pamoja na usanifu wa kujiepusha unaogunduliwa kulingana na idadi ya CPU; jedwali la kusubiri kwa semaforu zenye majina kwenye Windows hutumia `ihash`.
- `shm`: Kuingiza `thiserror`. Zinazoongezwa: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` na `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Pia hufungua `std`. Huongeza kukabiliana kwa kila thread na hesabu za kusoma zinazofanyika (`spin_stat::Stats`, `take` na `record_*`), ili zana za kupima ziwezi kuhusisha kusubiri kwenye thread; hesabu za uchaguzi ziko kwenye `hio_chan::spin_stat`. Kimezimwa awali; baada ya kufunguliwa, kila hatua ya kukabiliana huongeza maamuzi machache.

Wakati `std` imezimwa (`--no-default-features`), kipakiti chote huchanzwa kwa `#![no_std]` + `alloc`: pete ndani ya mchakato, mstari wa nafasi moja, mistari iliyogawanywa, `Backoff`, `AwakeFlag` na `ShmParkTable`/`ShmParkCtx` bado zinapatikana; awamu ya kutoa nafasi ya kukabiliana inapungua hadi `core::hint::spin_loop()`, mipimbo hutumia `fence` ya kifaa tu; `park`, `Doorbell`, `OsSharedPark` na kubadilisha `std::io::Error` huondolewa. Kuzima `shm` pia huondoa pete za kumbukumbu za pamoja, slab ya kumbukumbu za pamoja, `ShmError` na utegemezi wa `thiserror`; wakati huu mti wa utegemezi hauna `std`, `libc` wala `windows-sys`.

## Mpangilio wa faili

Utekelezaji unaotajwa kwa njia kutoka nje pekee unabaki na `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); moduli nyingine zote ni za ndani, na vitu vilivyofichuliwa hutolewa kutoka kwenye mzizi wa crate kwa mstari mmoja.

- `src/lib.rs`: Taja moduli, udhibiti wa vipengele na utoaji wa vitu vilivyofichuliwa.
- `src/raw.rs`: Trait za `RawQueue` na `RawSelectQueue`.
- `src/pad.rs`: Chujio cha usawazishaji wa mistari ya kumbukumbu `CachePad`.
- `src/lap.rs`: Hesabu za namba za tiketi na usakauji wa nafasi kwa pete yenye mipaka.
- `src/heap.rs`: Kupunguza idadi ya kufuta heap chini ya glibc, kuepusha kuita `malloc_trim` kila mara inapofutwa kumbukumbu.
- `src/shm_util.rs`: Msaada wa usawazishaji, hesabu ya mpangilio na uhakiki wa mipaka ya eneo la pamoja.
- `src/spsc_ring.rs`: Pete ya SPSC yenye mipaka na toleo la kutegemeza baadaye.
- `src/mpsc_ring.rs`: Pete ya MPSC yenye mipaka.
- `src/mpmc_ring.rs`: Pete ya MPMC yenye mipaka.
- `src/turn_ring.rs`: Pete ya tiketi inayoshirikiwa na `MpscRing` na `MpmcRing`; aina ya ndani, haitolewi nje.
- `src/seg_spare.rs`: Puli ya vipande vya ziada `SparePool` na maktaba ya kipande `SpareBlock` kwa mistari iliyogawanywa; aina za ndani.
- `src/one.rs`: Mistari ya SPSC, MPSC, MPMC yenye uwezo wa 1.
- `src/seg_spsc.rs`: Mstari wa SPSC uliougawanywa usio na mipaka.
- `src/seg_mpsc.rs`: Mstari wa MPSC uliougawanywa usio na mipaka, mnyororo mmoja wa tiketi, FIFO ya jumla kati ya wafanyabidi.
- `src/seg_shard.rs`: Mbinu ya njia inayoshirikiwa na mistari ya MPSC na MPMC iliyogawanywa: kumbukumbu ya njia za thread, orodha ya uwekaji wa utelekezi, ushindani wa uwekaji wa kwanza, kufanikisha vipande vya ziada, ukaguzi wa bitumap na uharibifu (kipengele cha `std`).
- `src/seg_mpsc_shard.rs`: Toleo la MPSC usio na mipaka lililogawanywa kulingana na thread za mtengenezaji; kila njia ina `MpscSeg` yake huru; FIFO ndani ya thread moja, bila utaratibu kati ya thread (kipengele cha `std`).
- `src/seg_mpmc.rs`: Mstari wa MPMC uliougawanywa usio na mipaka, mnyororo mmoja wa tiketi, FIFO ya jumla kati ya wafanyabidi.
- `src/seg_mpmc_shard.rs`: Toleo la MPMC usio na mipaka lililogawanywa kulingana na thread za mtengenezaji; kila njia ina `MpmcSeg` yake huru; wateja hukagua njia zote; FIFO ndani ya thread moja, bila utaratibu kati ya thread (kipengele cha `std`).
- `src/awake.rs`: Alama ya kuamsha yenye hali tatu.
- `src/sleep_gate.rs`: Lango la usingizi `SleepGate`, lenye hali ya kufanikisha iliyoko njiani `PENDING`.
- `src/oneshot.rs`: Uhamisho wa thamani moja mara moja `OneshotTx`, `OneshotRx` na `oneshot` (kipengele cha `std`).
- `src/backoff.rs`: Kukabiliana kwa kuzunguka na kutoa nafasi.
- `src/park.rs`: Kusubiri kwa anwani ndani ya mchakato, kuamsha na kugonga (kipengele cha `std`).
- `src/barrier.rs`: Mipimbo ya kumbukumbu kwenye mipaka ya kuamsha, katika makundi manne.
  - Jozi zisizo sawa: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Kwenye Linux, kusajili `membarrier` iliyoharakishwa kunatoa sifuri za vitufe vya kifaa kwenye njia ya joto; kwenye Windows, `compiler_fence` pamoja na `FlushProcessWriteBuffers` kwenye njia ya baridi; `light_barrier_free` huarifu ikiwa nusu nyepesi ya mahali hapa haihitaji vitufe vya kifaa, ili mpigaji programu alege kati ya maktaba mawili.
  - SC sawa: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Msaada wa uchunguzi baada ya RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Kizuizi cha kusimama: `park_fence`.
- `src/park_shared.rs`: Kiendesha cha `SharedPark` kati ya michakato (kipengele cha `std`) na jedwali la kusubiri la pamoja linalotumika bila `std`.
- `src/shm_ring.rs`: Pete za SPSC na MPSC za kumbukumbu za pamoja (kipengele cha `shm`).
- `src/shm_slab.rs`: Slab ya kumbukumbu za pamoja iliyogawanywa kurasa (kipengele cha `shm`).
- `src/spin_stat.rs`: Kukabiliana kwa kila thread na hesabu za kusoma zinazofanyika (kipengele cha `spin-stats`).
- `src/error.rs`: `ShmError` (kipengele cha `shm`).

## Matumizi na API

Mzunguko wa ndani ya mchapishaji, safu ya kisuru moja na safu ya vipande zote huandaa `hio_queue::RawQueue`. Mbinu za kupakia na kutoka nje kwa mipamo ni `unsafe`: msemaji lazima ahakikishe kwamba kila safu ina idadi inayoruhusiwa ya watoa na watumiaji; SPSC mtotoja mmoja mtumiaji mmoja, MPSC watotoa wengi mtumiaji mmoja, MPMC yoyote. `len`, `cap`, `is_empty` na `is_full` ni mifuruko ya kusoma tu, inayoweza kushirikiwa kwa usalama. `MultiProducer` na `MultiConsumer` huweka alama safu kuruhusu watotoa wengi au watumiaji wengi; njia za juu ndio inayoweka vikwazo vya kupikaa visanduku vya mipamo. `LazySpscRing` huandaa `RawQueue` tu; mzunguko wenye mipaka, safu za kisuru moja na safu za vipande zinaandaa `RawSelectQueue` pia, kwa faida ya kichaguzi kupokea data kwa hatua mbili.

### Mzunguko wenye mipaka

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Mfano huu ni mtotoja na mtumiaji pekee.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Toleo linalotokea kwa usalama linapatikana katika `examples/queue_basic.rs` (lililoonyesha pia ushirikiano wa kisuru moja na safu ya vipande).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` huunda safu yenye uwezo wa kina wa `cap`.

`SpscRing` na `LazySpscRing` huandaa `unsafe push_batch` na `unsafe pop_batch`; `MpscRing` huandaa `unsafe pop_batch` (msemaji lazima awe mtumiaji pekee). `unsafe pop_batch_mapped` ya SPSC inasonga mifuruko ya mtumiaji hata kufeliwa kwa paniki ya kufunga kinachomudu; kisuru kilichotolewa hakijatuliwa tena; kufunga cha kugeuza hakuruhusiwi kutembelea mzunguko huo. `LazySpscRing` haigawii mstatili wa visuru kabla ya kuandika la kwanza; `is_allocated` hujulikisha hali hiyo.

`MpscRing` na `MpmcRing` zinautumia pamoja mzunguko wa ndani wa namba ya tikiti `TurnRing`, zinataja visuru kwa namba ya tikiti, zinatumia mstahi wa `Release` wa kisuru kutoa vipengele na kuingiza miguu isiyo sawa (mgongo rahisi wa mtotoa, mgongo mzito wa upande unaosimama), zikiwa na utambuzi wa safu tupu ya kichaguzi; upande wa mtumiaji wa `MpscRing` huandika namba yake ya kumbukumbu tu, haitumi CAS.

### Ushirikiano wa kisuru moja na safu ya vipande

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Mfano huu ni mtotoja na mtumiaji pekee.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` hazipokei uwezo; uwezo wa kina umethibitishwa kuwa 1, hali na kisuru vinakaa ndani ya muundo.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` huunda safu isiyo na mipaka. `push` haurudi kushindwa, bali ni `unsafe`; msemaji lazima awe mtotoja pekee; `try_pop` pia inahitaji mtumiaji pekee. `trim_spare` hutoa sehemu katika mazinga ya ziada na kurudi idadi.

### Kuwaga, Kutoroka na Kusimama

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Mtoaji: inarudi true lengo limewawahi, hakuhitaji utambuzi wa mchapishaji; ikiwa kuwaga kinachodai halijapita, analinda utambuzi wa mchapishaji mwenyewe
let already_awake = flag.mark_notified();
// Mzunguko wa lengo: hutoa IDLE, inarudi kama kuna kuwaga kinachoikabili nalo
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Toleo linalotokea kwa usalama linapatikana katika `examples/wake_backoff.rs`.

`new` ya `AwakeFlag` inarudi hali ya `AWAKE`; `set_awake` hutoa arifa zinazosubiri, `reset_to_idle` hutoa `IDLE` kabla ya kulala. `mark_notified` hurekodi kuwaga na kurudi kama inahitaji utambuzi wa mchapishaji kwa sasa: inarudi kweli lengo linawawahi; ikiwa kuna tu kiti cha `NOTIFIED` inashirikisha mtoaji mwingine anayesaidia bado, kwanza tumia kuzunguka kikubwa kutoroka kumsubiri mpaka apite, ikiwa lengo linageuka `AWAKE` linakubaliwa kuwafiachwa, ikiwa dhamiri ya kuthamini imeondolewa, athamini upya na kurudi uongo, msemaji analinda utambuzi wa mchapishaji.

`BackoffCfg::new(spin_limit, yield_limit)` huweka bajeti; `Backoff::new` hutumia muundo wa kimataifa sasa, `with_cfg` hutumia muundo wa moja kwa moja, `with_profile` hupokea kina cha kuzunguka na kutoroka kinachotokana na `HardwareProfile`, `for_selector_wait` hutumiwa kwa kumsimamisha kichaguzi. `spin`, `snooze`, `yield_now` husonga mfululizo, `is_done` hujulikisha maji ya bajeti, `reset` huanza upya. `set_cfg` hufuta muundo wa mchapishaji, `active_cfg` inarudi muundo unaotumika.

`wait`, `wait_timeout`, `wake_one`, `wake_all` ya sehemu ya `hio_queue::park` huendesha `AtomicU32`. `Doorbell` huandaa `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` na `park_until`.

### Kiunganishi cha Safu ya Chumvi

`RawQueue` huweka `Item` na `IS_BOUNDED`, na kuandaa mbinu zifuatazo:

- `unsafe try_push_ptr`: husogea kipengele kimoja kutoka kiashiria; wakati inashindikana, haki ya umiliki huhamishiwa kwa safu.
- `unsafe try_push`, `unsafe try_push_one`: kupakia kwa thamani, kushindikana kurudi thamani ya asili; msemaji lazime awe mtotoja anayeuruhusiwa na safu hiyo. `try_push_one` inataja mara moja tu: mzunguko umejaa hushindika mara moja, haiendeshi kuzunguka kwa marafiki ya mzunguko umejaa unaozimya mtoaji, ili usafirishaji usio na saba na `try_send` washike bajeti ya ripoti mwenyewe.
- `unsafe try_pop`, `unsafe try_pop_final`: kutoka nje kipengele; msemaji lazime awe mtumiaji anayeuruhusiwa na safu hiyo, ile ya pili inatumika kwa njia ya kumsubiri na kuchagua kwa utambuzi.
- `len`, `cap`, `is_empty`, `is_full`: kuuliza urefu na uwezo, `cap` ya safu isiyo na mipaka inarudi `None`.

`RawSelectQueue` huongeza `Token` na `CLAIM_ON_SELECT`, na kuandaa:

- `unsafe try_select`: kutafuta kipengele kioja kilichofuata kilichosomwa na kurudi token; `CLAIM_ON_SELECT` ikiwa kweli, inathamini kisuru pia.
- `unsafe read_token`: kutoka nje kipengele kwa token.
- `unsafe drop_token`: Huta token ya nafasi ambayo haijasomwa; inahitaji kuitwa wakati `CLAIM_ON_SELECT` ni true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` na `MpmcShardSeg` zina `CLAIM_ON_SELECT` ya true; mabadiliko mengine ni false.

`CachePad<T>` hufafanua thamani kulingana na mstari wa kashé; inajiunda kwa `CachePad::new`, na uga uliofichuliwa hubeba thamani ya ndani moja kwa moja.

### Kusubiri kati ya michakato

`OsSharedPark` hutekeleza `wait_u32`, `wake_one` na `wake_all` za `hio_trait::SharedPark`. macOS hatafututa `os_sync_wait_on_address` kupitia `dlsym`; Linux hutumia `FUTEX_WAIT_BITSET` na muda wa mwisho wa saa ya monotoni; Miri hutumia jedwali la ndani ya mchakato; mifumo mingine hurudisha `Unsupported`. Jedwali la ndani ya mchakato hugawanya vikundi kwa kutumia hashi ya anwani; `wake_one` huamsha kikundi chote, wengine wanaosubiri ndani ya kikundi wakiangalia tena thamani zao na kuzungumza upya; anwani zinazogongana hazipotezi maamsho.

`ShmParkTable<BUCKET>` ni jedwali la hesabu za kusubiri lililo katika kichwa cha eneo la pamoja, lenye `magic`, `region_hash` na `wait_cnt_li`; `init_in_place(region_hash)` hufanisha uanzishaji. Neno la kila kikundi linaandaa epoch inayozungushwa katika biti 16 za juu, hesabu ya kusubiri ya epoch ya sasa katika biti 16 za chini. Kusubiri kati ya michakato kwa Windows huzungusha semafora 16 zilizo na majina kwa mujibu wa `epoch & 15`; anwani tofauti ndani ya kikundi kilekile hazibadilani maamsho.

`ShmParkCtx::new(table, base_addr)` hufunga jedwali la kusubiri pamoja na anwani ya msingi ya ramani ya mchakato wa sasa; `rel_offset` hubadilisha anwani ya atomiki kuwa ofseti ndani ya ramani. Kwenye Windows, muktadha huu hushikilia vinywani vya semafora zilizo na majina vilivyofunguliwa kwa ajili ya kusubiri kati ya michakato, na `CloseHandle` hufanywa kwa pamoja wakati muktadha unapoondolewa; hakuna tena kashé ya kudumu ya kiwango cha mchakato.

### Petu ya kumbukumbu ya pamoja na muundo wa kurasa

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

Toleo kamili linaloweza kutekelezwa lipo katika `examples/shm_ring.rs`.

`ShmSpscRing` na `ShmMpscRing` zina anwani ya msingi ya eneo la pamoja linalofafanuliwa angalau kwa baiti 128; `ShmRingHdr`, `ShmProducerLine` na `ShmConsumerLine` ziko katika ofseti 0, 128 na 256 mtawalia. Aina za vipengele vya pete hizo mbili zinahitaji `Copy`; `ShmPagedSlab` inahitaji `ShmPlain`, yaani aina ya `Copy` isiyo na padding, isiyo na viashiria na yenye kila muundo wa biti halali; thamani za msingi na mizumo tayari zimefanywa. `usize` na `isize` hutumia upana sawa wa neno kwenye pande zote mbili; wakati wa kushiriki kati ya majengo tofauti, lazima tumike aina zenye upana uliowekwa.

Muundo unaofafanuliwa kwa `#[repr(C)]` unaweza kutekelezwa mwenyewe mradi tu vigae havina padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Vigae vimepangwa kwa ukaribu bila padding, na muundo wote wa biti wa nambari halali.
unsafe impl ShmPlain for Row {}
```

Uundaji na uunganishaji:

- `required_byte_len(cap)` hurudisha idadi sahihi ya baiti.
- `init_in_slice` huanzisha ndani ya sehemu inayoweza kuandikiwa.
- `unsafe init_raw` huanzisha kwenye kiashiria cha awali cha ramani.
- `unsafe attach_raw` na `unsafe attach_shm` hufunga ramani iliyoezishwa tayari; `attach_shm` hupokea `hio_trait::ShmRegion`.

`ShmSpscRing` hutoa `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` na `cap`. `ShmMpscRing` hutoa `try_push`, `try_pop`, `len`, `is_empty` na `cap`.

Petu ya SPSC hutenganisha hali za mtayarishaji na mtumiaji, na inafaa kutumia petu moja kwa kila PID ya mchakato wa kazi. Petu ya MPSC hudhani kwamba watayarishaji wanaaminiana: ikiwa mtayarishaji anaporomoka baada ya kuchukua `tail` lakini kabla ya kutangaza `slot.turn`, mtumiaji atasimama kwenye nafasi hiyo isiyokamilika.

`ShmPagedSlab<T: ShmPlain>` hughawia nafasi ndani ya eneo lililopangwa mapema kwa ukubwa thabiti, na hutoa `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` na `for_each_live`.

Ikiwa funge la `update` linapanda, nafasi hurejeshwa katika hali ya `TAG_LIVE` ya kabla ya uboreshaji; mizigo haijaandikwa upya, na vinywani vya zamani vinaendelea kuwa halali. Nafasi zilizogawiwa zinarekebisha biti za ramani ya biti zilizofutwa kimakosa na `free` iliyoshinda.

Kutorumbika kwa upande unaoandika katikati ya `alloc` au `update` kitakayafanya nafasi hiyo ibaki daima katika hali ya uandikaji: `free`, `update` na `try_read_snapshot` zote zitaushindwa nayo, na nafasi hiyo haigawiwi tena. Mipaka ya upande wa petu inayohusika na kutorumbika imeandikwa katika hati ya moduli ya `src/shm_ring.rs`; sehemu hii ni ya slab.

Hali za nafasi zimeashiriwa kwa `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` na `TAG_RETIRED`; baada ya kizazi kufikia `SHM_GEN_MAX`, nafasi huzituliwa milele. `ShmHandle` hupakia namba ya kurasa, namba ya nafasi na kizazi, na hutoa `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` na `from_u64`.

`ShmError` inajumuisha `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` na `SlabFull`. `ShmSlabHdr` ni muundo wa kichwa cha slab uliofichuliwa; muundo wa nafasi haufichuliwi nje.

## Maelezo ya tathmini ya utendaji

${ ./bench/detail.md }
