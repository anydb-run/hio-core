# hio_queue

Cyd gydrannau ciwiau heb law a chof rhannu rhwng brosesau y weithredydd hio. Mae'n darparu cylchoedd terfynedig, trosglwyddo â chynhwysedd 1, ciwiau segmentedig heb derfyn, a chylchoedd a slabiau tudalennu ar fapiadau cof rhannu. Mae'r ochr ysgogi yn cynnig bandrychau tri-chyflwr, osgoi ymwybodol o ddeonoleg, aros cyfeiriad o fewn proses, a gyrrwyr futexes a wait-on-address rhwng brosesau.

Nid yw'r ciwiau eu hunain ond yn defnyddio gweithrediadau atomig; mae parcio a ysgogi'n mynd trwy galwadau system y platfform, ac ar systemau heb brototeipau aros cyfeiriad maent yn dychwelyd i dabl bwcedau newid amodol o fewn proses. Mae cylchoedd o fewn proses, ciwiau un slot a chiwiau segmentedig i gyd yn disgyn i'r rhyngwyneb `RawQueue`, felly nid oes angen i'r dewisydd a'r rhesymeg aros wahaniaethu rhwng mathau penodol o giw.

## Asesiad perfformiad

${ ./bench.md }

## Nodweddion craidd

- Ynysu llinellau cysgod: mae `CachePad` yn alinio yn ôl llinell cysgod yr pensaernïaeth darged (128 bait ar gyfer x86_64, aarch64, arm64ec, powerpc64), ac mae cwrsor y cynhyrchwr a'r defnyddiwr ar linellau gwahanol i osgoi rhannu ffug.
- Cylchoedd terfynedig: mae trefnau slotiau `SpscRing`, `MpscRing` a `MpmcRing` wedi'u trefnu yn ôl y cynhwysedd rhesymegol; mae rhifau tocyn yn neidio dros y lleoliadau pen draw sydd heb eu defnyddio ym mhob cylch, ac nid yw'r cynhyrchwr yn darllen cwrsor y defnyddiwr ar y llwybr cyflym. Mae `SpscRing` a `LazySpscRing` yn cefnogi ychwanegu a thynnu ar ysgolion, ac mae `MpscRing` yn cefnogi tynnu ar ysgolion; nid yw `LazySpscRing` yn neilltuo cof slotiau cyn y sgrifenniad cyntaf.
- Trosglwyddo un slot: mae `OneSpsc` yn defnyddio un slot a gair cyflwr atomig, tra bod `OneMpsc` a `OneMpmc` yn defnyddio dwy slot a rhifau tocyn; mae'r cynhwysedd rhesymegol wedi'i gyfyngu i 1, mae'r storio'n fewnlinol ac nid oes neilltuo cof heap.
- Ciwiau segmentedig: nid oes terfyn ar gynhwysedd `SpscSeg`, `MpscSeg` a `MpmcSeg`; mae negeseuon wedi'u trefnu mewn blociau, mae blociau a ddarllenwyd yn mynd i'r pwll wrth gefn, ac yn y cyflwr sefydlog nid yw'r rhannwr yn cael ei alw'n droeon.

  Mae pob slot o fewn bloc yn cario cyflyrau `WRITE`, `READ`, `DESTROY`, ac mae'r darllenydd olaf yn adfer y bloc cyfan.

  Mae cynhyrchwyr yn defnyddio CAS i hawlio rhif tocyn; mae'r cynhyrchwr sy'n hawlio'r slot olaf sydd ar gael o fewn bloc yn gosod y bloc dilynol cyn ysgrifennu'r gwerth, fel nad yw'r defnyddiwr yn neidio dros floc a adferwyd wrth chwilio am y bloc dilynol.

  Nid yw defnyddwyr `MpscSeg` ond yn darllen slotiau a gyhoeddwyd; mae defnyddwyr `MpmcSeg` yn hawlio rhif tocyn yn gyntaf, ac yna yn aros nes i'r cynhyrchwr cyfatebol ysgrifennu'r gwerth.

  Ar y MPMC heb derfyn, mae `MpmcShardSeg` sy'n rhannu yn ôl gwregydion cynhyrchu hefyd: mae pob llan yn giw segmentedig annibynnol sy'n cadw ei holl brotocol adfer ei hun, felly nid yw cynhyrchwyr a defnyddwyr yn gystadlu am yr un llinell rhifau tocyn; mae defnyddwyr yn sganio dim ond y llannoedd a ddefnyddiwyd yn ôl y map bit `used`.

  Mae llannoedd yn cael eu gosod ar alw, ac mae pob un yn cysgodi ychydig o flociau wrth gefn yn unig; nid yw lannoedd nad ydynt wedi eu defnyddio'n neilltuo blociau negeseuon.
- Bandrych ysgogi: mae `AwakeFlag` yn cadw'r tri chyflwr `IDLE`, `NOTIFIED`, `AWAKE`; mae `mark_notified` yn dychwelyd yn uniongyrchol pan fydd y targed eisoes yn ysgog, ac os darganfyddir bod ysgogiad rhywun arall ar y ffordd, mae'n aros nes i'r hawliad sefydlogi — os caiff ei ddychwelyd, mae'n hawlio eto ac yn dechrau galwad system; mae `reset_to_idle` yn dychwelyd yr ysgogiad a oedd yn gystadleu â chysgu, gan osgoi colli ysgogiadau.
- Gate cysgu unedig: mae `SleepGate` yn cyfuno cyflwr gate, llenwad llinell cysgod a pâr `light_barrier` / `heavy_barrier` mewn un lle, i'w rhannu rhwng y dewisydd, craidd yr amser rhedeg a chochlin UI. Y cyflyrau yw `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: ar ôl hawlio, mae'n aros yn `PENDING` yn gyntaf, ac dim ond pan fydd yr ysgogiad yn llwyddiannus y caiff ei osod yn `SIGNALED`; os methu, mae'n dychwelyd i `ARMED`. Felly, pan fydd y rhan sy'n gweld hawliad ar y ffordd yn aros nes iddo sefydlogi, yn hytrach na chymeru ysgogiad heb ei ddanfon fel rhybudd. Pan fydd ysgogiad yn methu, mae `AwakeFlag` yn tynnu'r bit `NOTIFIED`, fel na fydd ailgeisio wedi'i rwystro gan ei farc ei hun o'r blaenor.
- Trosglwyddo unwaith: mae `oneshot` yn defnyddio un `fetch_or` i gyhoeddi'r gwerth a'r ysgogiad, ac mae'r derbynnydd yn gallu ei dynnu gyda darllen unwaith; mae gwraceiddiolion asyncronaidd yn cael eu storio'n fewnlinol, ac nid yw arolygiadau droeon yn eu clonio eto; mae'n cefnogi arolygu asyncronaidd, derbyn heb aros, canslo ar y derbynnydd a chau seiliedig ar drop.
- Osgoi a pharcio: mae `Backoff` a `BackoffCfg` yn symud ymlaen yn ôl ddwy gyllideb — sblin a rhoi'r CPU i eraill — gan ddewis y gwerthoedd rhagosodedig yn ôl yr pensaernïaeth a nifer y CPUau ar gael; gall `set_cfg` drosi'r gosodiad cyffredinol. Mae'r modwl `park` yn darparu `wait`, `wait_timeout`, `wake_one`, `wake_all` o fewn proses, yn ogystal â `Doorbell` sydd â phâr o rwystrau anghymesur.
- Rhyngwyneb ciw crai: mae `RawQueue` yn unio ychwanegu, tynnu, a chwestiynnau hyd a chynhwysedd; mae `RawSelectQueue` yn defnyddio `try_select` i gael token ac `read_token` i symud elfennau; mae gweithrediadau MPMC yn meddiannu slot yn ystod y cam dewis.
- Cyfrifir arwyddfwrdd trefniant penawd y cof rhannu gan FNV-1a lleol; nid yw cylchoedd a slabiau rhannu yn defnyddio llyfrgellau hash. Dim ond ar gyfer storio cysgod tabl aros signalau enwog Windows y defnyddir `ihash`.
- Aros rhwng brosesau: mae `OsSharedPark` yn gweithredu `SharedPark` o [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). Ar macOS mae'n defnyddio `os_sync_wait_on_address`, ac ar Linux mae'n defnyddio `FUTEX_WAIT_BITSET` gyda thymheredd cloc monotonig. Mae `ShmParkTable` a `ShmParkCtx` yn rhoi'r tabl cyfrif arosion mewn fapio rhannu ac yn cyfrifo ystumiau yn nhermyn sylfaen y mapio.
- Cylchoedd a slabiau cof rhannu: mae `ShmSpscRing` a `ShmMpscRing` yn mynegi mynegai mewnol fel ystum o ffitiau o sylfaen y mapio, gan alluogi eu hychwanegu ar gyfeiriadau rhithwir gwahanol mewn prosesau gwahanol; mae `ShmPagedSlab` yn darparu darlleniadau snapshot gan ddefnyddio tudalennau sefydlog, map bit a seqlock cenedlaethol.

## Rheoli nodweddion

- `default`: yn actifadu `std` a `shm` ar yr un pryd.
- `std`: yn actifadu hefyd `hio_trait/std`, `thiserror?/std`, `libc` a `ihash` (dim ond ar gyfer nodweddion Windows). Mae'n ychwanegu aros cyfeiriad o fewn proses a dorbell (`park`, `Doorbell`, `OsSharedPark`), trosglwyddo unwaith `oneshot`, trawsnewid `ShmError` i `std::io::Error`, ac arosiad gosodiad osgoi yn ôl nifer y CPUau; mae tabl aros signalau enwog Windows yn defnyddio `ihash`.
- `shm`: Cyflwyno `thiserror`. Ychwanegu `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` a `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Agor `std` ar yr un pryd. Ychwanegu cyfrifnyddion lleol i'r gwthyn ar ymddeoliad a darlleniadau inflight (`spin_stat::Stats`, `take` a `record_*`), er mwyn i offer mesur briodoli aros i wthyn; mae cyfrifnyddion y dewisydd yn `hio_chan::spin_stat`. Wedi'u ddiffodd yn ddiofyn, ac ar ôl eu hagor mae pob cam ymddeoliad yn ychwanegu ychydig o gyfarwyddiadau.

Pan fydd `std` wedi'i ddiffodd (`--no-default-features`), caiff y crate cyfan ei gyfieithu gyda `#![no_std]` + `alloc`: mae cylchoedd mewn-proses, ciwiau un-slot, ciwiau wedi'u rhannu'n segmentau, `Backoff`, `AwakeFlag` a `ShmParkTable`/`ShmParkCtx` i gyd yn dal i fod ar gael, mae cam rhoi'r gorau yn y fframwaith ymddeoliad yn dychwysgu i `core::hint::spin_loop()`, ac mae rhestegau cof yn defnyddio `fence` caledwedd pur; caiff `park`, `Doorbell`, `OsSharedPark` a throsiadau `std::io::Error` eu tynnu. Os caiff `shm` ei ddiffodd hefyd, caiff cylchoedd cof rhannu, slab cof rhannu, `ShmError` a'r ddibyniaeth `thiserror` eu tynnu hefyd; ar hyn o bryd nid oes `std`, `libc` na `windows-sys` yn y goeden ddibyniaeth.

## Drefn ffeiliau

Dim ond y gweithrediadau sy'n cael eu cyfeirio allan yn ôl llwybr sy'n cadw `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); mae'r gweddill o fodiwlau yn breifat, ac mae eitemau cyhoeddus i gyd yn cael eu hallforio'n wastad o racen y crate.

- `src/lib.rs`: Datganiadau modiwl, rheoli nodweddion ac allforio cyhoeddus.
- `src/raw.rs`: `RawQueue` a `RawSelectQueue` trait.
- `src/pad.rs`: Ceidwad aliniad llinell storio caead `CachePad`.
- `src/lap.rs`: Cyfrifiad rhifau tocyn a mapio slotiau ar gyfer cylch â therfyn.
- `src/heap.rs`: Crynu adferiad y bryn o dan glibc, i osgoi ysgogi `malloc_trim` ar bob rhyddhau.
- `src/shm_util.rs`: Cymorth ar gyfer aliniad, cyfrifo trefn a gwirio ffiniau'r ardal rhannu.
- `src/spsc_ring.rs`: Cylch SPSC â therfyn a fersiwn â neilltuo diogel.
- `src/mpsc_ring.rs`: Cylch MPSC â therfyn.
- `src/mpmc_ring.rs`: Cylch MPMC â therfyn.
- `src/turn_ring.rs`: Cylch rhifau tocyn a ddefnyddir gan `MpscRing` a `MpmcRing` yn gyffredin; math mewnol, heb ei hallforio i'r tu allan.
- `src/seg_spare.rs`: `SparePool` ar gyfer cronfa blociau wrth gefn y ciw wedi'i rannu'n segmentau, a'r protocol bloc `SpareBlock`; math mewnol.
- `src/one.rs`: Ciwiau SPSC, MPSC a MPMC â chynhwysedd 1.
- `src/seg_spsc.rs`: Ciw SPSC wedi'i rannu'n segmentau heb derfyn.
- `src/seg_mpsc.rs`: Ciw MPSC wedi'i rannu'n segmentau heb derfyn, un gadwyn rhif tocyn, FIFO cyffredinol ymhlith gynhyrchwyr.
- `src/seg_shard.rs`: Mechanwaith llwybrau a ddefnyddir gan giwiau MPSC a MPMC wedi'u haniadu yn gyffredin: storio caead llwybrau gwthyn, tabl gosod diogel, cystadleuaeth wrth osod am y tro cyntaf, adfer blociau wrth gefn, sganio bitmap a dinistrio (nodwedd `std`).
- `src/seg_mpsc_shard.rs`: Fersiwn MPSC heb derfyn wedi'i haniadu yn ôl gwthyn cynhyrchu, un `MpscSeg` annibynnol ym mhob llwybr, FIFO o fewn yr un gwthyn ac anhrefn rhwng wthynnau (nodwedd `std`).
- `src/seg_mpmc.rs`: Ciw MPMC wedi'i rannu'n segmentau heb derfyn, un gadwyn rhif tocyn, FIFO cyffredinol ymhlith gynhyrchwyr.
- `src/seg_mpmc_shard.rs`: Fersiwn MPMC heb derfyn wedi'i haniadu yn ôl gwthyn cynhyrchu, un `MpmcSeg` annibynnol ym mhob llwybr, canlynnwyr yn sganio pob llwybr; FIFO o fewn yr un gwthyn ac anhrefn rhwng wthynnau (nodwedd `std`).
- `src/awake.rs`: Arwydd deffro tri-chyflwr.
- `src/sleep_gate.rs`: Porth cysgu `SleepGate`, gan gynnwys y cyflwr `PENDING` o ddal yn y ffordd.
- `src/oneshot.rs`: Drosglwyddo un gwerth unwaith yn unig `OneshotTx`, `OneshotRx` a `oneshot` (nodwedd `std`).
- `src/backoff.rs`: Ymddeoliad trwy gylchu a rhoi'r gorau.
- `src/park.rs`: Aros, deffro a chleddyf ar gyfer cyfeiriadau mewn-proses (nodwedd `std`).
- `src/barrier.rs`: Rhestegau cof ar ffiniau deffro, wedi'u haniadu'n bedair grŵp.
  - Pâr anghymesur: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Wrth gofnodi `membarrier` wedi'i gyflymu ar Linux, mae'r llwybr poeth heb rhesteg caledwedd; ar Windows, defnyddir `compiler_fence` ynghyd â `FlushProcessWriteBuffers` ar y llwybr oer; mae `light_barrier_free` yn adrodd a yw hanner ysgafn y system leol yn osgoi rhesteg caledwedd, er mwyn i'r galw ddewis rhwng y ddau brotocol.
  - SC cymesur: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Cymorth archwilio ar ôl RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Rhesteg parcio: `park_fence`.
- `src/park_shared.rs`: Gyriant `SharedPark` rhwng brosesau (nodwedd `std`) a thabl aros rhannu sydd ar gael heb `std`.
- `src/shm_ring.rs`: Cylchoedd SPSC a MPSC cof rhannu (nodwedd `shm`).
- `src/shm_slab.rs`: Slab cof rhannu wedi'i rannu'n dudalennau (nodwedd `shm`).
- `src/spin_stat.rs`: Cyfrifnyddion lleol i'r gwthyn ar ymddeoliad a darlleniadau inflight (nodwedd `spin-stats`).
- `src/error.rs`: `ShmError` (nodwedd `shm`).

## Defnydd a rhyngwynebau

Mae'r cylchoedd mewn-proses, y rhestrau un-slot a'r rhestrau segmentol i gyd yn gweithredu `hio_queue::RawQueue`. Mae'r dulliau ar gyfer y penau push a pop yn `unsafe`: rhaid i'r galwyr sicrhau bod gan bob rhestr y nifer cywir o gynhyrchwyr a defnyddwyr a ganiateir—un cynhyrchydd ac un defnyddiwr ar gyfer SPSC, llawer o gynhyrchwyr ac un defnyddiwr ar gyfer MPSC, a nifer ddiddiwedd ar gyfer MPMC. Mae `len`, `cap`, `is_empty` a `is_full` yn gorneli darllen-unig y gellir eu rhannu'n ddiogel. Mae'r labeli `MultiProducer` a `MultiConsumer` yn nodi bod y rhestr yn caniatáu llawer o gynhyrchwyr neu ddefnyddwyr, ac mae sianelau lefel uchel yn defnyddio hyn i gyfyngu ar glonio deynhynion penau. Dim ond `RawQueue` y mae `LazySpscRing` yn ei weithredu; mae'r cylchoedd â chyfyngiad eraill, y rhestrau un-slot a'r rhestrau segmentol yn gweithredu `RawSelectQueue` hefyd, er mwyn i'r dewiswyr gasglu data mewn dau gam.

### Cylchoedd â chyfyngiad

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// DIOGELWCH: Yr enghraifft hon yw'r unig gynhyrchydd ac unig ddefnyddiwr.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Gweler `examples/queue_basic.rs` am fersiwn gyflawn a gweithredadwy (sy'n dangos trosglwyddo un-slot a rhestrau segmentol hefyd).

Mae `SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` a `MpmcRing::new(cap)` yn creu rhestrau â chynhwysedd rhesymegol o `cap`.

Mae `SpscRing` a `LazySpscRing` yn darparu `unsafe push_batch` a `unsafe pop_batch`, tra bod `MpscRing` yn darparu `unsafe pop_batch` (rhaid i'r galwr fod yn unig ddefnyddiwr). Pan fydd y clos mapio yn panicio, mae `unsafe pop_batch_mapped` ar gyfer SPSC yn dal i symud y cornel defnyddiwr ymlaen, ni ddarllenir y slotiau a ddynnwyd eto; ni ddylai'r clos mapio alw'r un cylch droeon. Nid yw `LazySpscRing` yn neilltuo'r trefniant slotiau cyn y sgrifenniad cyntaf, ac mae `is_allocated` yn adrodd ei statws.

Mae `MpscRing` a `MpmcRing` yn rhannu'r cylch rhif tocyn mewnol `TurnRing`, sy'n lleoli slotiau yn ôl eu rhif tocyn, ac yn defnyddio marciau slot `Release` i gyhoeddi elfennau gyda barrieriau anghymesur—barrier ysgafn ar ochr gynhyrchu a barrier trwm ar ochr ddefnydd—sy'n cyd-fynd â phrofiad y dewiswr o ddarganfod rhestrau gwag; dim ond ei ffeil storio ceudod ei hun y mae ochr defnyddio `MpscRing` yn ei hysgrifennu, heb ddefnyddio CAS.

### Trosglwyddo un-slot a rhestrau segmentol

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// DIOGELWCH: Yr enghraifft hon yw'r unig gynhyrchydd ac unig ddefnyddiwr.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

Nid yw `OneSpsc::new()`, `OneMpsc::new()` na `OneMpmc::new()` yn derbyn cynhwysedd; mae eu cynhwysedd rhesymegol wedi'i sefydlogi ar 1, ac mae'r statws a'r slot wedi'u hollinio yn y strwythur.

Mae `SpscSeg::new()`, `MpscSeg::new()` a `MpmcSeg::new()` yn creu rhestrau heb gyfyngiad. Nid yw `push` yn dychwelyd methiant, ond mae'n `unsafe` ac rhaid i'r galwr fod yn unig gynhyrchydd; mae `try_pop` hefyd yn gofyn am unig ddefnyddiwr. Mae `trim_spare` yn rhyddhau blociau o'r pwll ychwanegol ac yn dychwelyd eu nifer.

### Cynhyrfu, ymddebygu a pharcio

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Yr anfonwr: os yw'r targed eisoes yn ysgafn, dychwelir true heb alwad system; os yw'r cynhyrfiad ar y ffordd heb ei gadarnhau, mae'r galwr yn dechrau'r alwad system ei hun
let already_awake = flag.mark_notified();
// Cylch y targed: cyhoeddir IDLE, ac dychwelir a oes cynhyrfiad cystadleuol yn bodoli
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Gweler `examples/wake_backoff.rs` am fersiwn gyflawn a gweithredadwy.

Mae `new` ar `AwakeFlag` yn dychwelyd statws `AWAKE`; mae `set_awake` yn clirio hysbysiadau a oedd yn aros i'w prosesu, ac mae `reset_to_idle` yn cyhoeddi `IDLE` cyn mynd i gysgu. Mae `mark_notified` yn cofnodi'r cynhyrfiad ac yn adrodd a oedd angen alwad system y tro hwn: dychwelir true os yw'r targed yn ysgafn; os dim ond y bit `NOTIFIED` sydd yna, mae hynny'n golygu bod alwad anfonwr arall yn dal ar y ffordd, felly mae'r cod yn troelli'n gyfyngedig i roi'r cyfle i'r alwad honno sefydlogi. Os yw'r targed yn newid i `AWAKE`, ystyrir bod yr hysbysiad wedi'i gyflawni; os caiff y honiad ei ddwyn yn ôl, caiff ei honni eto a dychwelir false, gan adael i'r galwr ddechrau'r alwad system.

Mae `BackoffCfg::new(spin_limit, yield_limit)` yn pennu'r cyllideb; mae `Backoff::new` yn defnyddio'r gosodiad cyffredinol presennol, mae `with_cfg` yn defnyddio gosodiad penodol, mae `with_profile` yn derbyn `HardwareProfile` i bennu dyfnderoedd troelli a rhoi'r cyfle, ac mae `for_selector_wait` ar gyfer aros rwystredig gan y dewiswr. Mae `spin`, `snooze` a `yield_now` yn symud y dilyniant ymlaen, mae `is_done` yn adrodd pan fydd y cyllideb wedi'i ddefnyddio'n llwyr, ac mae `reset` yn ailgychwyn. Mae `set_cfg` yn drosi'r gosodiad ar lefel y broses, ac mae `active_cfg` yn dychwelyd y gosodiad gweithredol.

Mae `wait`, `wait_timeout`, `wake_one` a `wake_all` yn y modiwl `hio_queue::park` yn gweithredu ar `AtomicU32`. Mae `Doorbell` yn darparu `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` a `park_until`.

### Rhyngwyneb y rhestrau crai

Mae `RawQueue` yn diffinio `Item` a `IS_BOUNDED`, ac yn darparu'r dulliau canlynol:

- `unsafe try_push_ptr`: symud un elfen o bwyntiwr; os yw'n llwyddiannus, trosglwyddir perchnogaeth yr elfen i'r rhestr.
- `unsafe try_push` a `unsafe try_push_one`: gwthio yn ôl gwerth; os methu, dychwelir y gwerth gwreiddiol. Rhaid i'r galwr fod yn gynhyrchydd a ganiateir ar y rhestr honno. Dim ond unwaith y mae `try_push_one` yn profi: os yw'r cylch yn llawn, mae'n methu ar unwaith heb redeg y troelliad ychwanegol ar gyfer anfonwyr wedi'u rhwystro, gan adael i anfonwyr asincronaidd a `try_send` reoli eu cyllideb ailgeisio eu hunain.
- `unsafe try_pop` a `unsafe try_pop_final`: dynnu allan elfen; rhaid i'r galwr fod yn ddefnyddiwr a ganiateir ar y rhestr honno, defnyddir y fersiwn olaf i adolygu ar ôl aros a phrosesau dewis.
- `len`, `cap`, `is_empty` a `is_full`: ymholi am hyd a chynhwysedd; mae `cap` yn dychwelyd `None` ar gyfer rhestrau heb gyfyngiad.

Mae `RawSelectQueue` yn ychwanegu `Token` a `CLAIM_ON_SELECT`, ac yn darparu:

- `unsafe try_select`: ceisio dewis yr elfen darllenadwy nesaf a dychwelyd token; os yw `CLAIM_ON_SELECT` yn true, mae'n meddiannu'r slot ar yr un pryd.
- `unsafe read_token`: tynnu allan yr elfen yn ôl y token.
- `unsafe drop_token`: dileu token sy'n cymryd slot heb ei darllen; rhaid ei alw pan fo `CLAIM_ON_SELECT` yn true.

Mae `CLAIM_ON_SELECT` yn true ar gyfer `MpmcRing`, `OneMpmc`, `MpmcSeg` a `MpmcShardSeg`; mae'r gweddill yn false.

Mae `CachePad<T>` yn cyfartal gwerthoedd i linellau storio mewn cache; caiff ei lunio gan `CachePad::new`, ac mae'r maes cyhoeddus yn cario'r gwerth mewnol yn uniongyrchol.

### Aros rhwng prosesau

Mae `OsSharedPark` yn gweithredu `wait_u32`, `wake_one` a `wake_all` o `hio_trait::SharedPark`. Ar macOS, mae'n dadansoddi `os_sync_wait_on_address` drwy `dlsym`; ar Linux, mae'n defnyddio `FUTEX_WAIT_BITSET` a chyrn cloc monotonig; ar Miri, mae'n defnyddio tabl mewn-proses. Ar systemau eraill, mae'n dychwelyd `Unsupported`. Mae'r tabl mewn-proses yn rhannu i bwcedi yn ôl hash yr cyfeiriad; mae `wake_one` yn ysgogi'r bwced cyfan, ac mae'r gweddill o arosyddion yn y bwced yn ailwiri eu gwerthoedd eu hunain cyn parcio eto; ni fydd cyfeiriadau sy'n gwrthdaro yn colli eu hysgogiadau.

`ShmParkTable<BUCKET>` yw tabl cyfrif aros ar ddechrau'r ardal a rennir, gan gynnwys `magic`, `region_hash` a `wait_cnt_li`; mae `init_in_place(region_hash)` yn cwblhau'r ymgychwyn. Yn y geiriau pob bwced, mae epoch cylchredol yn y 16 bit uchaf a chyfrif aros yr epoch cyfredol yn y 16 bit isaf. Mae aros rhwng prosesau ar Windows yn cylchredeg 16 signal enwog yn ôl `epoch & 15`; ni all cyfeiriadau gwahanol yn yr un bwced ddwyn eu hysgogiadau oddi wrth ei gilydd.

Mae `ShmParkCtx::new(table, base_addr)` yn rhwymo'r tabl aros i sylfaen fapio'r broses gyfredol; mae `rel_offset` yn trosi cyfeiriad atomig yn ystum o fewn y fapio. Ar Windows, mae'r cyd-destun hwn yn dal deiliau signal enwog a agorwyd ar gyfer aros rhwng prosesau, a thaliwn eu cau'n gyfun drwy `CloseHandle` wrth iddo gael ei ddadfeilio; nid oes storfa barhaol ar lefel broses bellach.

### Strwythurau cylch cof a rhannu tudalennau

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

Gweler `examples/shm_ring.rs` am fersiwn gyflawn a gweithredadwy.

Mae sylfaen yr ardal a rennir ar gyfer `ShmSpscRing` a `ShmMpscRing` yn cael ei chyfartal o leiaf i 128 bait; mae `ShmRingHdr`, `ShmProducerLine` a `ShmConsumerLine` ar ystmiau 0, 128 a 256 yn y drefn honno. Mae angen i fathau elfennau'r ddau gylch weithredu `Copy`; mae `ShmPagedSlab` yn gofyn am `ShmPlain`, h.y. math `Copy` heb padding nac arwyddion, ac y mae pob patrwm bit yn ddilys. Mae sgalarau ac arrayau eisoes wedi'u gweithredu. Defnyddir `usize` a `isize` ar yr un lled-fydd ar y ddwy ochr; wrth rannu rhwng pensaernïaethau, rhaid defnyddio mathau lled-sefydlog.

Gall strwythurau defnyddiwr â `#[repr(C)]` gael eu gweithredu'n benodol pan nad oes padding rhwng eu meysydd:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Mae'r meysydd wedi'u trefnu'n dynn heb padding, ac mae pob patrwm bit cyfanrifol yn ddilys.
unsafe impl ShmPlain for Row {}
```

Lluniadu ac ychwanegu:

- Mae `required_byte_len(cap)` yn dychwelyd y nifer fanwl o feintiau.
- Mae `init_in_slice` yn ymgychwyn o fewn slice y gellir ysgrifennu iddo.
- Mae `unsafe init_raw` yn ymgychwyn ar bwyntiwr fapio crai.
- Mae `unsafe attach_raw` a `unsafe attach_shm` yn ychwanegu at fapio sydd eisoes wedi'i ymgychwyn; mae `attach_shm` yn derbyn `hio_trait::ShmRegion`.

Mae `ShmSpscRing` yn darparu `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` a `cap`. Mae `ShmMpscRing` yn darparu `try_push`, `try_pop`, `len`, `is_empty` a `cap`.

Mae cylch SPSC yn gwahanu cyflyrau'r cynhyrchydd a'r defnyddiwr, ac mae'n addas i bob PID proses weithio ddefnyddio un cylch. Mae cylch MPSC yn tybio bod cynhyrchwyr yn ymddiried yn ei gilydd: os bydd cynhyrchydd yn cwympo ar ôl ymgymryd â `tail` ond cyn cyhoeddi `slot.turn`, bydd y defnyddiwr yn parcio ar y slot anghyflawn hwnnw.

Mae `ShmPagedSlab<T: ShmPlain>` yn neilltuo slotiau o fewn ardal fapio cyson yn flaen, ac yn darparu `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` a `for_each_live`.

Os bydd y closer mewn `update` yn panicio, mae'r slot yn cael ei adfer i gyflwr `TAG_LIVE` o'r blaen; ni chafwyd y gorffen ei ysgrifennu drosodd, ac mae'r hen ddelw yn parhau'n ddilys. Bydd slotiau a neilltuwyd yn atgyweirio'r bitiau map a gliriodd `free` hwyrach yn anghywir.

Os bydd yr ysgrifennydd yn cwympo yng nghanol `alloc` neu `update`, bydd y slot yn aros yn y cyflwr ysgrifennu am byth: bydd `free`, `update` a `try_read_snapshot` i gyd yn methu ag ef, ac ni fydd yn cael ei neilltuo eto. Mae ffiniau cwympo ar ochr y cylch wedi'u disgrifio yn ddogfen fodiwl `src/shm_ring.rs`; dyma'r un ar gyfer y slab.

Mae cyflyrau slotiau wedi'u marcio gan `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` a `TAG_RETIRED`; pan fydd yr epoch yn cyrraedd `SHM_GEN_MAX`, caiff eu pensiynu'n barhaol. Mae `ShmHandle` yn pecynnu rhif tudalen, rhif slot ac epoch, ac yn darparu `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` a `from_u64`.

Mae `ShmError` yn cynnwys `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` a `SlabFull`. `ShmSlabHdr` yw strwythur pen slab a allforir; nid yw strwythurau slotiau'n cael eu hallforio.

## Manylion gwerthusiad perfformiad

${ ./bench/detail.md }
