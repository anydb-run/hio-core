# hio_queue

Senŝlosilaj vicoj kaj interprocesa komuna-memora komponanto por la hio-ekzekuta medio. Ĝi ofertas limigitajn ringojn, transdonon kun kapacito 1, senlimigitajn segmentitajn vicojn, kaj ringojn kaj paĝigitajn slab-ojn sur komuna-memora mapado. La vekiĝa flanko disponigas tristaŭan flagon, topologie konscian retiriĝon, adresatendon ene de procezo, kaj interprocesajn futex-ojn kaj wait-on-address-movilojn.

La vico mem uzas nur atomajn operaciojn; haltigo kaj vekiĝo iras tra platformaj sistemvokoj, kaj sur sistemoj sen primitivo por adresatendo oni retiriĝas al tablo de kondiĉvariablaj kubo-tavoloj ene de procezo. La ringoj, unu-fendaj kaj segmentitaj vicoj ene de procezo ĉiuj konformas al la interfaco `RawQueue`, do la elektanto kaj atendlogiko ne bezonas distingi inter la konkretaj vicitipoj.

## Rendimentaj provoj

${ ./bench.md }

## Ĉefaj ecoj

- Kahel-linia izolo: `CachePad` alĝustigas laŭ la kahellinio de la celarkitekturo (x86_64, aarch64, arm64ec, powerpc64 estas 128 bajtoj); la kursoroj de la produktantoj kaj konsumantoj troviĝas sur malsamaj linioj, evitante pseŝan kundividon.
- Limgiritaj ringoj: la fendoaj araĵoj de `SpscRing`, `MpscRing` kaj `MpmcRing` estas aranĝitaj laŭ la logika kapacito; la biletnumeroj preterlasas la neuzatajn vostajn poziciojn de ĉiu rondo, kaj la produktanto en la rapida vojo ne legas la konsumantan kursoron. `SpscRing` kaj `LazySpscRing` subtenas amasan enmetadon kaj eltiron, `MpscRing` subtenas amasan eltiron; `LazySpscRing` ne asignas fendan memoron antaŭ la unua skribo.
- Unu-fenda transdono: `OneSpsc` uzas unu fendon kaj atoman statvorton, `OneMpsc` kaj `OneMpmc` uzas du fendojn kaj biletnumerojn; la logika kapacito estas fiksita je 1, la datumoj estas enlinie konservataj, kaj neniu staka memoro estas asignata.
- Segmentitaj vicoj: la kapacito de `SpscSeg`, `MpscSeg` kaj `MpmcSeg` estas senlima; mesaĝoj estas organizitaj laŭ blokoj, kaj legita bloko eniras la rezervan rezervujon, tiel ke en stabila stato la asignilo ne estas ripetate vokata.

  Ĉiu fendo ene de bloko havas la statojn `WRITE`, `READ` kaj `DESTROY`; la lasta leganto reprenas la tutan blokon.

  La produktanto per CAS atribuas al si bileton; la produktanto, kiu atribuis al si la lastan disponeblan fendon en bloko, instalas la sekvan blokon antaŭ ol skribi la valoron, tiel ke la konsumanto, serĉante la sekvan blokon, ne preterpasos jam reprenitan blokon.

  La konsumantoj de `MpscSeg` legas nur la jam publikigitajn fendojn; la konsumantoj de `MpmcSeg` unue atribuas al si bileton kaj poste atendas, ke la koncerna produktanto skribu la valoron.

  Pri senlimaj MPMC, ekzistas ankaŭ `MpmcShardSeg`, kiu dividas laŭ produktantaj fadenoj: ĉiu vojeto estas memstara segmentita vico kun sia propra kompleta reprena protokolo; produktantoj kaj konsumantoj ne plu konkuras pri la sama bileta linio, kaj konsumantoj skanas nur la uzatajn vojetojn laŭ la bitalo `used`.

  Vojetoj estas instalataj laŭ bezono, kaj ĉiu konservas nur malmultajn rezervajn blokojn; neuzataj vojetoj ne asignas mesaĝajn blokojn.
- Vekiĝa flago: `AwakeFlag` tenas la tri statojn `IDLE`, `NOTIFIED` kaj `AWAKE`; `mark_notified` rekte revenas se la celo jam estas vekiĝinta; se ĝi trovas, ke vekiĝo de alia ankoraŭ estas envoje, ĝi unue atendas ĝis la atribuo finiĝos; se ĝi estas retirita, la flago estas denove atribuita kaj sistemvoko estas lanĉita. `reset_to_idle` revenas al la vekiĝo, kun kiu oni konkurensas por ensonorigi, evitante perdi vekiĝon.
- Unuigita dormpordo: `SleepGate` kunigas la pordostaton, kahel-linian plenigon kaj `light_barrier` / `heavy_barrier` en unu loko, por komuna uzo de la elektanto, la kerna funkciigaĵo kaj la UI-ciklo. La statoj estas `IDLE`, `ARMED`, `PENDING` kaj `SIGNALED`: post atribuo oni unue restas en `PENDING`; nur post sukcesa vekiĝo oni metas `SIGNALED`, kaj malsukceso revenigas al `ARMED`. Tial la flanko, kiu vidas atribuan operacion envoje, atendas ĝian finon anstataŭ konsideri nesenditan vekiĝon jam sciigita. `AwakeFlag` retiras la biton `NOTIFIED` ĉe malsukcesa vekiĝo, por ke la reprovo ne estu barata de sia propra antaŭa marko.
- Unufoja transdono: `oneshot` publikigas valoron kaj vekiĝon per unu `fetch_or`, kaj la ricevanto povas preni ĝin per unu legado; asinkronaj vekantoj estas konservataj enlinie, kaj ripeta sondado ne plurfoje klonas ilin. Ĝi subtenas asinkronan sondadon, neblokantan ricevadon, nuligon ĉe la ricevanto kaj fermadon bazitan sur drop.
- Retiriĝo kaj haltigo: `Backoff` kaj `BackoffCfg` progresas laŭ du niveloj de buĝeto — spinado kaj cedado —; la defaŭltaj valoroj estas elektataj laŭ arkitekturo kaj nombro de disponeblaj CPU-oj; `set_cfg` povas superverki la tutan konfiguron. La modulo `park` disponigas `wait`, `wait_timeout`, `wake_one` kaj `wake_all` ene de procezo, kaj ankaŭ `Doorbell` kun parigitaj malsimetriaj bariloj.
- Interfaco por krudaj vicoj: `RawQueue` unuigas enmetadon, eltiron, longon kaj kapaciton; `RawSelectQueue` uzas `try_select` por preni jeton kaj `read_token` por movi elementojn; MPMC-implementoj rezervas fendon en la elekta fazo.
- La identigilo de la aranĝo de la komuna-memora kapo estas kalkulata per loka FNV-1a; la komuna ringo kaj slab-o ne uzas hash-libraron; `ihash` estas uzata nur por la kachado de la atendotablo de nomitaj semaforoj en Windows.
- Interprocesa atendado: `OsSharedPark` efektivigas `SharedPark` de [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS uzas `os_sync_wait_on_address`, dum Linux uzas `FUTEX_WAIT_BITSET` kun monotonaj horloĝaj limtempoj. `ShmParkTable` kaj `ShmParkCtx` metas la atendokontan tablon en la komunan mapadon kaj konvertas ofsetojn laŭ la bazo de la mapado.
- Komuna-memora ringo kaj slab-o: `ShmSpscRing` kaj `ShmMpscRing` esprimas internajn indikilojn kiel bajtajn ofsetojn relative al la bazo de la mapado, tiel ke ili povas esti aldonitaj al malsamaj virtualaj adresoj en malsamaj procezoj; `ShmPagedSlab` provizas bildmomentan legadon per fiksitaj paĝoj, bitalo kaj generacia seqlock.

## Ecoŝaltiloj

- `default`: samtempe aktivigas `std` kaj `shm`.
- `std`: kune aktivigas `hio_trait/std`, `thiserror?/std`, `libc` kaj (nur por celoj de Windows) `ihash`. Ĝi aldonas adresatendon kaj sonorilon ene de procezo (`park`, `Doorbell`, `OsSharedPark`), unufojan transdonon per `oneshot`, konvertadon de `ShmError` al `std::io::Error`, kaj detektadon de retiriĝa konfiguro laŭ la nombro de CPU-oj; la atendotablo de nomitaj semaforoj en Windows uzas `ihash`.
- `shm`: Enkonduki `thiserror`. Aldoniĝis `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` kaj `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Simtempe aktivigi `std`. Aldoniĝis fadena-loka retiriĝo kaj inflight-aj legado-nombraj iloj (`spin_stat::Stats`, `take` kaj `record_*`), por ke mezuriloj atribuu atendadon al fadenoj; la elektilejaj nombraj iloj troviĝas en `hio_chan::spin_stat`. Defaŭlte malŝaltitaj; post aktivigo ĉiu retiriĝa paŝo aldonas kelkajn instrukciojn.

Kiam `std` estas malŝaltita (`--no-default-features`), la tuta pakaĵo estas kompilita per `#![no_std]` + `alloc`: la en-proceza ringo, unusloka vico, segmentita vico, `Backoff`, `AwakeFlag` kaj `ShmParkTable`/`ShmParkCtx` restas uzeblaj; la ceda fazo de retiriĝo degeneras al `core::hint::spin_loop()`, kaj bariloj uzas puran aparaturan `fence`; `park`, `Doorbell`, `OsSharedPark` kaj la konvertado al `std::io::Error` estas forigitaj. Plua malŝaltado de `shm` ankaŭ forigas la kunhavmemorajn ringojn, la kunhavmemorajn slab-ojn, `ShmError` kaj la `thiserror`-dependecon; tiam la dependeca arbo ne enhavas `std`, `libc` aŭ `windows-sys`.

## Dosieraranĝo

Nur tiuj implementoj, kiujn ekstere oni referencas laŭ dosiervojo, konservas `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); la ceteraj moduloj estas privataj, kaj ĉiuj publikaj elementoj estas unuece rekte elportitaj el la crate-radiko.

- `src/lib.rs`: Modulaj deklaroj, funkcipordoj kaj publikaj elportoj.
- `src/raw.rs`: La trajtoj `RawQueue` kaj `RawSelectQueue`.
- `src/pad.rs`: La kachelinia alĝustiga envolvilo `CachePad`.
- `src/lap.rs`: Biletnumeraj operacioj kaj slotmapado por limigita ringo.
- `src/heap.rs`: Sub glibc, la stakliberigo estas pakigita en pli grandajn partiojn por eviti, ke ĉiu liberigo aktivigu `malloc_trim`.
- `src/shm_util.rs`: Helpaj funkcioj por alĝustigo, aranĝkalkulado kaj limkontrolo en la kunhava regiono.
- `src/spsc_ring.rs`: Limigita SPSC-ringo kaj ĝia prokrastita-asigna varianto.
- `src/mpsc_ring.rs`: Limigita MPSC-ringo.
- `src/mpmc_ring.rs`: Limigita MPMC-ringo.
- `src/turn_ring.rs`: La biletnumera ringo komuna por `MpscRing` kaj `MpmcRing`; interna tipo, ne elportita ekstere.
- `src/seg_spare.rs`: La rezervblokaro `SparePool` kaj la blokprotokolo `SpareBlock` de la segmentita vico; internaj tipoj.
- `src/one.rs`: SPSC-, MPSC- kaj MPMC-vicoj kun kapacito 1.
- `src/seg_spsc.rs`: Senlima SPSC-segmentita vico.
- `src/seg_mpsc.rs`: Senlima MPSC-segmentita vico kun unu biletnumera ĉeno kaj tutprocesa FIFO inter produktantoj.
- `src/seg_shard.rs`: La ŝpura mekanismo komuna por MPSC- kaj MPMC-segmentitaj vicoj: fadena ŝpura kachado, prokrastita instaltablo, konkurenco ĉe la unua instalado, liberigo de rezervaj blokoj, bildskanado kaj detruo (funkcio `std`).
- `src/seg_mpsc_shard.rs`: La laŭ-produktanta-fadene dividita varianto de senlima MPSC; ĉiu ŝpuro havas sendependan `MpscSeg`, garantian FIFO ene de la sama fadeno sed senordige inter fadenoj (funkcio `std`).
- `src/seg_mpmc.rs`: Senlima MPMC-segmentita vico kun unu biletnumera ĉeno kaj tutprocesa FIFO inter produktantoj.
- `src/seg_mpmc_shard.rs`: La laŭ-produktanta-fadene dividita varianto de senlima MPMC; ĉiu ŝpuro havas sendependan `MpmcSeg`, kaj konsumantoj skanas ĉiujn ŝpurojn; garantian FIFO ene de la sama fadeno sed senordige inter fadenoj (funkcio `std`).
- `src/awake.rs`: Triŝtata veksignalo.
- `src/sleep_gate.rs`: La dormpordo `SleepGate`, inkluzive de la subprocesa akceptostato `PENDING`.
- `src/oneshot.rs`: Unufoja unuvalorala transdono per `OneshotTx`, `OneshotRx` kaj `oneshot` (funkcio `std`).
- `src/backoff.rs`: Retiriĝo per spinado kaj cedado.
- `src/park.rs`: En-proceza adresa atendado, vekigo kaj sonorilo (funkcio `std`).
- `src/barrier.rs`: Memobariloj ĉe veklimoj, dividitaj en kvar grupojn.
  - Asimetria parigo: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Kiam Linux registras rapidigitan `membarrier`, la varmpado havas neniun aparaturan barilon; Windows uzas `compiler_fence` plus malvarmpadan `FlushProcessWriteBuffers`. `light_barrier_free` raportas, ĉu la loka malpeza duonbarilo estas sen aparataraj bariloj, por ke la alvokanto elektu flankon inter la du protokoloj.
  - Simetria SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Post-RMW esploroj: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parka barilo: `park_fence`.
- `src/park_shared.rs`: La interprocesa pelilo `SharedPark` (funkcio `std`) kaj la sen-`std` uzebla kunhava atendotablo.
- `src/shm_ring.rs`: SPSC- kaj MPSC-ringoj de kunhava memoro (funkcio `shm`).
- `src/shm_slab.rs`: Paĝigita slab-o de kunhava memoro (funkcio `shm`).
- `src/spin_stat.rs`: Fadana-loka retiriĝo kaj inflight-aj legado-nombraj iloj (funkcio `spin-stats`).
- `src/error.rs`: `ShmError` (funkcio `shm`).

## Uzo kaj interfacoj

La ringaj, unu-fendaj kaj segmentitaj atendovicoj en-proceze ĉiuj efektivigas `hio_queue::RawQueue`. La aldonaj kaj eltiraj finaj metodoj estas `unsafe`: la vokanto devas certigi, ke ĉiu atendovico havas nur la permesitan nombron da produktantoj kaj konsumantoj — SPSC: unu produktanto kaj unu konsumanto, MPSC: pluraj produktantoj kaj unu konsumanto, MPMC: ajna nombro. `len`, `cap`, `is_empty` kaj `is_full` estas nur-legataj indikiloj, kiujn oni sekure povas kundividi. La markiloj `MultiProducer` kaj `MultiConsumer` indikas, ke la atendovico permesas plurajn produktantojn aŭ konsumantojn; pli altaj kanaloj laŭ tio limigas la kloneblecon de finaj teniloj. `LazySpscRing` efektivigas nur `RawQueue`; la ceteraj limigitaj ringoj, unu-fendaj kaj segmentitaj atendovicoj ankaŭ efektivigas `RawSelectQueue`, por ke la elektanto faru dufazajn eltirojn.

### Limigitaj ringoj

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SEKURECO: Ĉi tiu ekzemplo estas la sola produktanto kaj konsumanto.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

La kompleta funkcianta versio troviĝas en `examples/queue_basic.rs` (ĝi ankaŭ montras unu-fendajn transdonojn kaj segmentitajn atendovicojn).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` kaj `MpmcRing::new(cap)` kreas atendovicojn kun logika kapacito `cap`.

`SpscRing` kaj `LazySpscRing` disponigas `unsafe push_batch` kaj `unsafe pop_batch`, dum `MpscRing` disponigas `unsafe pop_batch` (la vokanto devas esti la sola konsumanto). Ĉe SPSC, `unsafe pop_batch_mapped` antaŭenigas la konsumantan indikilon eĉ se la mapiga fermaĵo panikas; la jam eltiritaj fendoj ne estos denove legataj. La mapiga fermaĵo ne rajtas revoki la saman ringon. `LazySpscRing` ne asignas la fendaron antaŭ la unua skribo, kaj `is_allocated` raportas tiun staton.

`MpscRing` kaj `MpmcRing` kundividas la internan biletringan `TurnRing`, kiu lokalizas fendojn laŭ biletrnumeroj. Ili uzas fendojn de tipo `Release` por publikigi elementojn, kun malsimetriaj bariloj (malpeza barilo por produktantoj, pli forta por haltintaj konsumantoj), kiuj kongruas kun la detektado de malplenaj atendovicoj fare de la elektanto; la konsumanta flanko de `MpscRing` skribas nur en sian propran kaskadon kaj ne faras CAS.

### Unu-fendaj transdonoj kaj segmentitaj atendovicoj

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SEKURECO: Ĉi tiu ekzemplo estas la sola produktanto kaj konsumanto.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` kaj `OneMpmc::new()` ne ricevas kapaciton; ilia logika kapacito estas fiksita je 1, kaj la stato kaj fendoj estas enlinie inkluzivitaj en la strukturo.

`SpscSeg::new()`, `MpscSeg::new()` kaj `MpmcSeg::new()` kreas senlimajn atendovicojn. `push` ne returnas malsukceson, sed estas `unsafe`; la vokanto devas esti la sola produktanto. `try_pop` same postulas solan konsumanton. `trim_spare` liberigas blokojn el la rezerva poŝelo kaj returnas ilian nombron.

### Vekado, retiriĝo kaj haltado

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sendanto: se la celo jam vekiĝis, returnas true sen sistemo-voko; se subvoja vekado ankoraŭ ne konfirmiĝis, la sendanto mem iniciatas sistemo-vokon.
let already_awake = flag.mark_notified();
// Celo en ciklo: publikigas IDLE kaj returnas, ĉu ekzistas konkuranta vekado.
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

La kompleta funkcianta versio troviĝas en `examples/wake_backoff.rs`.

`new` de `AwakeFlag` returnas la staton `AWAKE`; `set_awake` forigas pendentajn sciigojn, kaj `reset_to_idle` publikigas `IDLE` antaŭ ol eniri dormon. `mark_notified` registras vekadon kaj raportas, ĉu ĉi-foje necesas sistemo-voko: se la celo estas veka, ĝi returnas veron; se ekzistas nur la bito `NOTIFIED`, tio signifas, ke sistemo-voko de alia sendanto ankoraŭ estas subvoje — tiam oni unue faras limigitan spinadon por cedi kaj atendi ĝian konfirmiĝon; se la celo ŝanĝiĝas al `AWAKE`, la sciigo konsideriĝas liverita; se la postulo estas retirita, oni denove postulas ĝin kaj returnas falson, tiel ke la vokanto mem iniciatu sistemo-vokon.

`BackoffCfg::new(spin_limit, yield_limit)` difinas la buĝeton; `Backoff::new` uzas la nunan tutan agordon, `with_cfg` uzas eksplicitan agordon, `with_profile` ricevas `HardwareProfile` por derivi la profundon de spinado kaj cedado, kaj `for_selector_wait` estas por blokita atendado de la elektanto. `spin`, `snooze` kaj `yield_now` antaŭenigas la sinsekvon, `is_done` raportas, ke la buĝeto elĉerpiĝis, kaj `reset` rekomencas ĝin. `set_cfg` superverkas la procezan agordon, kaj `active_cfg` returnas la nun efikan agordon.

La metodoj `wait`, `wait_timeout`, `wake_one` kaj `wake_all` de la modulo `hio_queue::park` operacias sur `AtomicU32`. `Doorbell` disponigas `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` kaj `park_until`.

### Interfaco de krudaj atendovicoj

`RawQueue` difinas `Item` kaj `IS_BOUNDED`, kaj disponigas la jenajn metodojn:

- `unsafe try_push_ptr`: movas unu elementon de poentilo; ĉe sukceso la posedo transiras al la atendovico.
- `unsafe try_push` kaj `unsafe try_push_one`: aldonas elementon laŭ valoro; ĉe malsukceso ili returnas la originalan valoron. La vokanto devas esti produktanto permesita de tiu atendovico. `try_push_one` kontrolas nur unufoje: se la ringo estas plena, ĝi tuj malsukcesas sen ruli la plen-ringan indulgan spinadon de blokanta sendanto; tio estas destinita por asinkronaj sendoj kaj `try_send`, kiuj mem regas la buĝeton por reprovadoj.
- `unsafe try_pop` kaj `unsafe try_pop_final`: eltiras elementon; la vokanto devas esti konsumanto permesita de tiu atendovico. La lasta estas destinita por denova kontrolado en atendaj kaj elektaj vojoj.
- `len`, `cap`, `is_empty` kaj `is_full`: kontrolas la longon kaj kapaciton; por senlimaj atendovicoj `cap` returnas `None`.

`RawSelectQueue` aldonas `Token` kaj `CLAIM_ON_SELECT`, kaj disponigas:

- `unsafe try_select`: provas elekti la sekvan legeblan elementon kaj returnas tokenon; se `CLAIM_ON_SELECT` estas true, ĝi ankaŭ okupas la fendon.
- `unsafe read_token`: eltiras elementon laŭ tokeno.
- `unsafe drop_token`: forĵeti nelegitajn tokenojn, kiuj okupas spacojn; bezonas voki ĝin kiam `CLAIM_ON_SELECT` estas vera.

`MpmcRing`, `OneMpmc`, `MpmcSeg` kaj `MpmcShardSeg` havas `CLAIM_ON_SELECT` vera; la ceteraj efektivigoj havas ĝin falsa.

`CachePad<T>` alĝustigas valorojn laŭ kaŝmemoraj linioj; ĝi estas konstruita per `CachePad::new`, kaj la publikaj kampoj rekte enhavas la internan valoron.

### Atendo inter procezoj

`OsSharedPark` efektivigas `wait_u32`, `wake_one` kaj `wake_all` de `hio_trait::SharedPark`. macOS per `dlsym` analizas `os_sync_wait_on_address`; Linux uzas `FUTEX_WAIT_BITSET` kun limdato de la monotona horloĝo; Miri uzas internprocezan tabelon; aliaj sistemoj returnas `Unsupported`. La internproceza tabelo dividas en ujojn laŭ adresaj haŝoj; `wake_one` vektas la tutan ujon, kaj la aliaj atendantoj en la ujo, post rekontrolo de siaj propraj valoroj, denove haltas. Vekoj por konflikantaj adresoj ne perdiĝas.

`ShmParkTable<BUCKET>` estas atendokvanta tabelo ĉe la komenco de la kundivida regiono, enhavanta `magic`, `region_hash` kaj `wait_cnt_li`; `init_in_place(region_hash)` kompletigas la iniciadon. Ĉiu vorto de ujo metas la rotacian epokon en la suprajn 16 bitojn kaj la atendokvanton de la nuna epoko en la malsuprajn 16 bitojn. La interproceza atendado sub Windows rotacias 16 nomitajn semaforojn laŭ `epoch & 15`; malsamaj adresoj en la sama ujo ne reciproke ŝtelas vekojn.

`ShmParkCtx::new(table, base_addr)` ligas la atendotabelon al la mapada bazadreso de la nuna procezo; `rel_offset` konvertas atomajn adresojn en ofsetojn ene de la mapado. Sub Windows tiu kunteksto posedas la pritraktantojn de la nomitaj semaforoj malfermitaj por interproceza atendado; ĉe la detruo de la kunteksto ili ĉiuj estas fermitaj per `CloseHandle`, kaj ne plu ekzistas daŭra kaŝmemoro sur proceza nivelo.

### Kundividaj memora ringoj kaj paĝigaj strukturoj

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

La kompleta funkcianta versio troviĝas en `examples/shm_ring.rs`.

La bazadreso de la kundivida regiono de `ShmSpscRing` kaj `ShmMpscRing` devas esti alĝustigita al almenaŭ 128 bajtoj; `ShmRingHdr`, `ShmProducerLine` kaj `ShmConsumerLine` troviĝas respektive ĉe ofsetoj 0, 128 kaj 256. La elementtipoj de ambaŭ ringoj devas plenumi `Copy`; `ShmPagedSlab` postulas `ShmPlain`, tio estas `Copy`-tipon sen plenigo, sen poentiloj kaj validan por ajna bita ŝablono; skalaroj kaj vicoj jam estas efektivigitaj. `usize` kaj `isize` estas uzataj kun la sama vortlarĝo ĉe ambaŭ flankoj; por kundivido inter malsamaj arkitekturoj oni devas uzi tipojn kun fiksa larĝo.

Propraj strukturoj kun `#[repr(C)]` povas mem efektivigi la bezonatan aranĝon, kondiĉe ke iliaj kampoj ne havu plenigon:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SEKURECO: Kampoj estas dense aranĝitaj sen plenigo, kaj ĉiuj bitaj ŝablonoj de entjeroj estas validaj.
unsafe impl ShmPlain for Row {}
```

Konstruado kaj alkroĉado:

- `required_byte_len(cap)` returnas la precizan bezonatan bajtolongon.
- `init_in_slice` inicias en skrivebla tranĉaĵo.
- `unsafe init_raw` inicias ĉe kruda mapada poentilo.
- `unsafe attach_raw` kaj `unsafe attach_shm` alkroĉas al jam iniciita mapado; `attach_shm` ricevas `hio_trait::ShmRegion`.

`ShmSpscRing` disponigas `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` kaj `cap`. `ShmMpscRing` disponigas `try_push`, `try_pop`, `len`, `is_empty` kaj `cap`.

La SPSC-ringo izolas la statojn de produktanto kaj konsumanto, kaj taŭgas por havi unu ringon por ĉiu labora procezo laŭ sia PID. La MPSC-ringo supozas reciprokecon inter produktantoj: se produktanto kolapsas post preni la `tail` sed antaŭ publikigo de `slot.turn`, la konsumanto haltos ĉe tiu nekompleta spaco.

`ShmPagedSlab<T: ShmPlain>` asignas spacojn ene de fiksa antaŭmapita regiono kaj disponigas `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` kaj `for_each_live`.

Kiam la fermita funkcio de `update` panikas, la spaco revenas al la antaŭĝisnuriga stato `TAG_LIVE`; la ŝarĝo ne estas modifita, kaj la malnova pritraktanto restas valida. Asignitaj spacoj riparas la bitojn de la bitarto, kiujn malfruaj `free`-vokoj erare malŝaltis.

Se la verkanto kolapsas meze de `alloc` aŭ `update`, la koncerna spaco restos por ĉiam en verkada stato: `free`, `update` kaj `try_read_snapshot` ĉiuj malsukcesos ĉe ĝi, kaj ĝi ne plu estos asignita. La kolapslimoj ĉe la ringa flanko estas priskribitaj en la modulaj dokumentoj de `src/shm_ring.rs`; tiu ĉi punkto priskribas la flankon de la slabo.

La statoj de spacoj estas markitaj per `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` kaj `TAG_RETIRED`; kiam la generacio atingas `SHM_GEN_MAX`, la spaco estas por ĉiam emeritigita. `ShmHandle` pakas la paĝnumeron, spacnumeron kaj generacion, kaj disponigas `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` kaj `from_u64`.

`ShmError` enhavas `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` kaj `SlabFull`. `ShmSlabHdr` estas la eksportita strukturo de la slaba kapo; la strukturoj de spacoj ne estas eksteren eksportitaj.

## Detaloj de rendimentaj testoj

${ ./bench/detail.md }
