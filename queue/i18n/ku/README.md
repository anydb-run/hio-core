# hio_queue

Rêzên bêqeflê û komponentên bîra hevpar a navber-pêvajoyî di dema xebatê ya hio de. Ew xelekên bi sînor, radestkirina bi kapasîteya 1, rêzên parçeyî yên bê-sînor, û xelek û slabên rûpelkirî li ser naxşandina bîra hevpar pêşkêş dike. Aliyê hişyarkirinê nîşaneyên sê rewşan, dûrketina agahdariya topolojiyê, bendana navnîşanê di hundurê pêvajoyê de, û lûgerên futex û wait-on-address di navbera pêvajoyan de pêşkêş dike.

Rêz bi xwe tenê operasyonên atomî bi kar tîne; rawestandin û hişyarkirin gaziyên pergala platformê bi kar tînin, û li ser pergalên ku protîva bendana navnîşanê tune ye vedigerin tabloya kevên guherbarên şertî yên di hundurê pêvajoyê de. Xelek, yek-şûn û rêzên parçeyî yên di hundurê pêvajoyê de bi awayekî yekgirtî dikevin nav navgîniya `RawQueue`; hilbijêr û mantiqa bendanê ne hewce ye ku cureyê taybetî yê rêzê cuda bikin.

## Nirxandina performansê

${ ./bench.md }

## Taybetmendiyên bingehîn

- Veqetandina xeta cache-ê: `CachePad` li gorî xeta cache-ya mîmariya armancê hevrêz e (x86_64, aarch64, arm64ec, powerpc64 bi 128 bayt), kursorên hilberîner û xerîdar li xetên cuda ne, ji dûrxistina hevparbûna derewîn.
- Xeleka bi sînor: rêza şûnan a `SpscRing`, `MpscRing`, `MpmcRing` li gorî kapasîteya mentiqî hatiye rêxistankirin; hejmarên biletan cihên dawiya her çerxê yên nebikaranînê derbas dikin, û hilberîner di rêya bilez de kursora xerîdar naxwîne. `SpscRing` û `LazySpscRing` zêdekirin û derxistina komî piştgirî dikin, `MpscRing` jî derxistina komî piştgirî dike; `LazySpscRing` berî nivîsandina yekem bîra şûnan veqetîne nake.
- Radestkirina yek-şûnî: `OneSpsc` şûnek yekane û peyama rewşa atomî bi kar tîne; `OneMpsc` û `OneMpmc` du şûn û hejmarên biletan bi kar tînin; kapasîteya mentiqî bi sabît 1 e, hilanîn di cih de ye, bîra heapê nayê veqetandin.
- Rêza parçeyî: kapasîteya `SpscSeg`, `MpscSeg`, `MpmcSeg` sînorê jorîn tune ye; peyam li gorî blokan tên rêxistinkirin, blokên xwendî dikevin komola amadebûnê, û di rewşa aram de aranjker carcarî naye gazîkirin.

  Her şûn di hundirê blokê de rewşên `WRITE`, `READ` û `DESTROY` hene; xwînerê dawî tevahiya blokê vedigire.

  Hilberîner bi CAS hejmarê biletê distîne; hilberînerê ku şûna dawî ya berdest di hundirê blokê de distîne, berî ku nirxê binivîse bloka paşîn saz dike, ji ber vê yekê dema xerîdar bloka paşîn lê digere, bloka ku berê hatiye vegerandin derbas nake.

  Xerîdarên `MpscSeg` tenê şûnên weşandî dixwînin; xerîdarên `MpmcSeg` pêşî hejmarê biletê distînin, paşê li bendê dimînin ku hilberînerê têkildar nirxê binivîse.

  MPMC-ya bê-sînor herwiha `MpmcShardSeg` heye ku li gorî têlên hilberîneran rêçan çêdike: her rêç rêzeke parçeyî ya serbixwe ye û protokola vegerandinê ya xwe bi tevahî diparêze; hilberîner û xerîdar êdî li ser heman xeta hejmarên biletan nakin şer, û xerîdar li gorî bitmapa `used` tenê rêçên bikaranînî lê dipîvin.

  Rêç li gorî pêdiviyê tên sazkirin û her yek tenê çend blokên amade li cache-ê diparêze; ji bo rêçên bikaranînê nayê kirin blokên peyamê nayên veqetandin.
- Nîşaneya hişyarkirinê: `AwakeFlag` sê rewşên `IDLE`, `NOTIFIED` û `AWAKE` diparêze; `mark_notified` dema hedef jixwe hişyar e rasterast vedigere, dema ku bibîne hişyarkirina kesekî din hîn di rê de be pêşî li bendê dimîne destnîşankirin qediya, heke were vegerandin jî ji nû ve destnîşan dike û gaziyê pergalê dest pê dike; `reset_to_idle` hişyarkirina ku bi xewê re pêşbaziyê dike vedigere, ji windabûna hişyarkirinê dûr dikeve.
- Derya yekgirtî ya xewê: `SleepGate` rewşa kontrola deriyê, dagirtina xeta cache-ê û cotên `light_barrier` / `heavy_barrier` di cihêkê de kom dike, da ku hilbijêr, bingeha dema xebatê û çerxa UI bi hev bi kar bînin. Rewş `IDLE`, `ARMED`, `PENDING` û `SIGNALED` in: piştî destnîşankirinê pêşî li `PENDING` raweste; tenê dema hişyarkirin bi ser ket dibe `SIGNALED`, û heke têk biçe vedigere `ARMED`. Ji ber vê yekê aliyê ku destnîşankirinek di rê de dibîne li bendê dimîne heta qedişîbûnê, û hişyarkirina negihîştî wekî agahdarkirineke pêkhatî naseine. `AwakeFlag` dema hişyarkirin têk biçe bita `NOTIFIED` vedigire, da ku hewldana nû ji aliyê nîşana xwe ya berê ve neyê astengkirin.
- Radestkirina yekcarî: `oneshot` bi `fetch_or`-eke yekcarî nirxê weşan dike û hişyar dike; aliyê wergir bi xwendineke yekcarî dikare wê bistîne; waker-ên asînkron di cih de tên hilanîn, lêgerîna dubare klona wan nake, û piştgirî dide lêgerîna asînkron, wergirtina bêbend, betalkirina aliyê wergir û girtina li ser bingeha drop.
- Dûrketin û rawestandin: `Backoff` û `BackoffCfg` li gorî du astên budceyê — spin-kirin û devjêberdanê — pêş diçin; nirxên standard li gorî mîmarî û hejmara CPU-yên berdest tên hilbijartin, û `set_cfg` dikare mîhengên giştî biguhezîne. Modula `park` di hundurê pêvajoyê de `wait`, `wait_timeout`, `wake_one` û `wake_all` pêşkêş dike, herwiha `Doorbell`-a bi barrierên asîmetrîk ên cot.
- Navgîniya rêza bingehîn: `RawQueue` zêdekirin, derxistin, pirsên dirêjahî û kapasîteyê bi awayekî yekgirtî pêşkêş dike; `RawSelectQueue` bi `try_select` token distîne û bi `read_token` hêmanan vediguhezîne; pêkanînên MPMC di qonaxa hilbijartinê de şûn digirin.
- Şopa avahîsaziya serê bîra hevpar bi FNV-1a-ya herêmî tê hesabkirin; xelek û slabên hevpar pirtûkxaneya hashê bi kar nayînin; `ihash` tenê ji bo cache-ya tabloya bendana semaforên bi nav li Windowsê tê bikaranîn.
- Bendana navber-pêvajoyî: `OsSharedPark` `SharedPark` a [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) pêk tîne; macOS `os_sync_wait_on_address` bi kar tîne, Linux jî `FUTEX_WAIT_BITSET` û demjimêra yekpare ya dema dawiyê bi kar tîne. `ShmParkTable` û `ShmParkCtx` tabloya hejmartina bendanê di naxşandina hevpar de datînin û li gorî bingeha naxşandinê offsetan veguherînin.
- Xelek û slabên bîra hevpar: `ShmSpscRing` û `ShmMpscRing` nîşanderên hundurîn wekî offsetên baytî li gorî bingeha naxşandinê nîşan didin, da ku li ser navnîşanên virtual ên cuda yên pêvajoyên cuda bên zêdekirin; `ShmPagedSlab` bi rûpelên sabît, bitmap û seqlock-a nifşî xwendina snapshotê pêşkêş dike.

## Kontrola taybetmendiyan

- `default`: `std` û `shm` herdu bi hev re çalak dike.
- `std`: bi hev re `hio_trait/std`, `thiserror?/std`, `libc` û (tenê ji bo hedefên Windowsê) `ihash` çalak dike. Bendana navnîşanê ya di hundurê pêvajoyê û deriyê (`park`, `Doorbell`, `OsSharedPark`), radestkirina yekcarî ya `oneshot`, veguhertina `ShmError` bo `std::io::Error`, herwiha mîhengên dûrketinê yên li gorî hejmara CPU-yên tê dîtin tên zêdekirin; tabloya bendana semaforên bi nav li Windowsê `ihash` bi kar tîne.
- `shm`：`thiserror` hat bixwebergirtin。Nû zêdekirî：`ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` û `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`。
- `spin-stats`：Bi girêdayî, `std` jî vedike。Hejmarokên paşveketina cuda-lî-ser-hevre û xwendina di-rê-de（inflight）hatine zêdekirin（`spin_stat::Stats`, `take` û `record_*`），da ku amûrên pîvanê çavdîriyê ji hêla hevre ve diyar bikin；hejmarokên hilbijêr li `hio_chan::spin_stat` cih digire。Bi awayekî giştî girtî ye；dema were vekirin, her gavê paşveketinê çend ferman zêde dike。

Dema `std` were girtin（`--no-default-features`），pakêta tevahî bi `#![no_std]` + `alloc` tê derxistin：xeleên di-nav-pêvajoyê de, rêzên slot-yek, rêzên beşdarî, `Backoff`, `AwakeFlag` û `ShmParkTable`/`ShmParkCtx` hîn jî belav in；beşa yield a paşveketinê dibe `core::hint::spin_loop()`, astengî bi hardware-ê tenê `fence` diçe；`park`, `Doorbell`, `OsSharedPark` û veguherîna `std::io::Error` tên derxistin。Gava `shm` jî were girtin, xeleên bîra parvekirî, slabê bîra parvekirî, `ShmError` û girêdayî `thiserror` jî tên derxistin；di vê rewşê de darê girêdayî de `std`, `libc` û `windows-sys` nîne。

## Rêbûna pelan

Tenê ew çareseriyên ku ji derve bi rê ve tên referanskirin `pub mod` diparêzin（`backoff`, `barrier`, `park`, `spin_stat`）；beşên din xweser in, û madeyên belav bi awayekî yekgirtî ji kokê crate têne derxistin。

- `src/lib.rs`：Bêhnanîna beşan, kontrola taybetmendiyan û derxistina belav。
- `src/raw.rs`：`RawQueue` û `RawSelectQueue` trait。
- `src/pad.rs`：Pêçandina hevsengkirina rêza cache `CachePad`。
- `src/lap.rs`：Hesabkirina hejmara bileta û naverkîna cihê ji xeleên sînordar。
- `src/heap.rs`：Kêmkirina batch a vegerandina heap di bin glibc de, da ku her azadkirin carekê `malloc_trim` bide destpêkirin。
- `src/shm_util.rs`：Alîkariya hevsengkirin, hesabkirina rêbûna û lêkolîna sînoran ji herêma parvekirî。
- `src/spsc_ring.rs`：Xeleên SPSC sînordar û guherîna veqandina dereng。
- `src/mpsc_ring.rs`：Xeleên MPSC sînordar。
- `src/mpmc_ring.rs`：Xeleên MPMC sînordar。
- `src/turn_ring.rs`：Xeleka hejmara bileta ya parvekirî ya `MpscRing` û `MpmcRing`, madeyeke navxweyî, ji derve nayê derxistin。
- `src/seg_spare.rs`：Pila blokên beramberê `SparePool` û protokola blokê `SpareBlock` ji rêzên beşdarî, madeyên navxweyî。
- `src/one.rs`：Rêzên SPSC, MPSC, MPMC bi qebazeya 1。
- `src/seg_spsc.rs`：Rêza SPSC beşdarî ya bê sînor。
- `src/seg_mpsc.rs`：Rêza MPSC beşdarî ya bê sînor, zincîra hejmara bileta ya tenê, FIFO ya giştî ya ji hêlên hilberîner。
- `src/seg_shard.rs`：Mekanîzma rêya şarî ya parvekirî ya MPSC û MPMC：cache ya rêya hevre, tabloya sazîna dereng, rekabetê ya saziya yekem, vegerandina blokên beramberê, lêkolîna nîşana bit û tunekirin（`std` taybetmendiyê）。
- `src/seg_mpsc_shard.rs`：Guherîna şarî li gorî hevreya hilberîner ji rêza MPSC beşdarî ya bê sînor, her rêyek `MpscSeg` a serbixwe, di nav heman hevre de FIFO, di nav hevre de bê rêz（`std` taybetmendiyê）。
- `src/seg_mpmc.rs`：Rêza MPMC beşdarî ya bê sînor, zincîra hejmara bileta ya tenê, FIFO ya giştî ya ji hêlên hilberîner。
- `src/seg_mpmc_shard.rs`：Guherîna şarî li gorî hevreya hilberîner ji rêza MPMC beşdarî ya bê sînor, her rêyek `MpmcSeg` a serbixwe, vexer di hemû rêyan de；di nav heman hevre de FIFO, di nav hevre de bê rêz（`std` taybetmendiyê）。
- `src/awake.rs`：Nîşana rabûna sê rewşî。
- `src/sleep_gate.rs`：Deriya xewê `SleepGate`, bi rewşa jêgirtina di-rê-de `PENDING`。
- `src/oneshot.rs`：Derbasbûna yekcarî ya nirxekî tenê `OneshotTx`, `OneshotRx` û `oneshot`（`std` taybetmendiyê）。
- `src/backoff.rs`：Paşveketina zivirandin û yield。
- `src/park.rs`：Çavdîriya adresê di-nav-pêvajoyê de, rabûn û deriyê（`std` taybetmendiyê）。
- `src/barrier.rs`：Astengîya bîrê li ser sînorê rabûnê, di çar koman de。
  - Cotên ne-hevseng：`light_barrier`, `heavy_barrier`, `light_barrier_free`。Dema Linux expedited `membarrier` tê qeydkirin, rêça germê bê çitê hardware ye, Windows bi `compiler_fence` diçe û rêya sar `FlushProcessWriteBuffers` e；`light_barrier_free` nîşan dide ka nîvê sivik ê evînî bi çitê hardware ve wê têkirin an na, da ku karker di navbera du protokolan de hilbijêre。
  - Hevseng SC：`sc_fence`, `sc_edge`, `sc_fence_after_rmw`。
  - Alîkariya lêkolînê piştî RMW：`light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`。
  - Çitê rawestandinê：`park_fence`。
- `src/park_shared.rs`：Şopandina `SharedPark` a di-navber-pêvajoyan de（`std` taybetmendiyê）û tabloya çavdîriya parvekirî ya bê `std` belav。
- `src/shm_ring.rs`：Xeleên SPSC û MPSC ên bîra parvekirî（`shm` taybetmendiyê）。
- `src/shm_slab.rs`：Slaba rûberî ya bîra parvekirî（`shm` taybetmendiyê）。
- `src/spin_stat.rs`：Hejmarokên paşveketina cuda-lî-ser-hevre û xwendina di-rê-de（`spin-stats` taybetmendiyê）。
- `src/error.rs`：`ShmError`（`shm` taybetmendiyê）。

## Bikaranîn û Rûpêv

Hemberên nav-xebatê, slot-yekî û rêzikên parçeyî hemû `hio_queue::RawQueue` pêk tînin. Rêyên push û pop yên dawî hemû `unsafe` in: rexnegir divê piştrast bike ku her rêzik tenê hejmara destûrdayî ya hilberîner û xerîv heye, SPSC yek hilberîner yek xerîv, MPSC gelek hilberîner yek xerîv, MPMC serbest. `len`, `cap`, `is_empty` û `is_full` nîşanderên tenê-xwendin in, dikarin bi ewlehiyî werin parvekirin. `MultiProducer` û `MultiConsumer` rêzikên gelek hilberîner an xerîv nîşan dikin; kanalan bilind-lihevî li gorî vê sînorê klonkirina destekên dawî dike. `LazySpscRing` tenê `RawQueue` pêk tîne; ringên hevseng, rêzika slot-yekî û rêzika parçeyî yên din hemû `RawSelectQueue` jî pêk tînin, ji bo hilbijêr danîna du-pêvajoyî.

### Giringên hevseng

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// EWLEHÎ: Ev nûnek tenê hilberîner û xerîv e.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Versiyona temam a pêkanînê li `examples/queue_basic.rs` (bi hev re slot-yekî û rêzika parçeyî jî nîşan dide).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` rêzika bi kapasîteya lojîkî ya `cap` çêdike.

`SpscRing` û `LazySpscRing` `unsafe push_batch` û `unsafe pop_batch` peyda dikin; `MpscRing` `unsafe pop_batch` peyda dike (rexnegir divê xerîvê tena be). `unsafe pop_batch_mapped` ya SPSC dema fonksiyona mapê panicê bike hîn nîşanderê xerîvê pêş dixe, slotên jêbirî ji nû ve nayên xwendin; fonksiyona mapê nabe li hember hemberê heman bikeve. `LazySpscRing` berî nivîsandina yekem rêzeke slotan nadin; `is_allocated` vê rewşê raporte dike.

`MpscRing` û `MpmcRing` hemberê navxweyî yê biletê `TurnRing` parve dikin, li gorî biletê cihê slotê diyar dikin, bi nîşana `Release` ya slotê elementan weşandine û baryerê ne-sîmetrîk (baryerê sivik li aliyê hilberîner, baryerê giran li aliyê rawestandî) bi kar tînin, bi lêgerîna rêzika vala ya hilbijêr têne cotkirin; aliyê xerîvê `MpscRing` tenê li xala cache ya xwe dinivîse, CAS nake.

### Slot-yekî û rêzika parçeyî

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// EWLEHÎ: Ev nûnek tenê hilberîner û xerîv e.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` kapasîteyê nagirin, kapasîteya lojîkî sabît e 1, rewş û slot di nav structê de ne.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` rêzika bê-sînor çêdikin. `push` serkeftinê naşîne, lê `unsafe` ye, rexnegir divê hilberînerê tena be; `try_pop` jî xerîvê tena dixwaze. `trim_spare` blokên di tora berevî de berdan dike û hejmara wan vedigerîne.

### Bixwarî, vegerandin û rawestandin

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Şandevan: gava armanc vexwebiyaye true vedigerîne, bêyî bixwaza bixwazê; gava bixwarî ya li serê nehatî qebûlkirin xwe wek bixwaza bixwazê
let already_awake = flag.mark_notified();
// Düzgûna armanc: `IDLE` weşandine, vedigerîne ka bixwarî ye ku bi wê re li hev dike an na
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Versiyona temam a pêkanînê li `examples/wake_backoff.rs`.

`new` a `AwakeFlag` rewşa `AWAKE` vedigerîne; `set_awake` agahdariya li hawirdinê jê dike, `reset_to_idle` berî rawestandina bixwarî `IDLE` weşandine. `mark_notified` bixwarî qeyd dike û raporte dike ka ev car hewceye bixwaza bixwazê an na: gava armanc vexwebiyaye rast vedigerîne; gava tenê bita `NOTIFIED` heye ew tê wateya bixwaza bixwazê şandeke din hîn li serê ye, berê guherîna sînorî çawa wê qebûl bike, gava armanc bibe `AWAKE` wek gihandî tê hesibandin, gava qebûl jê were qelandin ji nû ve qebûl bike û şa vedigerîne, rexnegir bixwaza bixwazê dike.

`BackoffCfg::new(spin_limit, yield_limit)` budceyê diyar dike; `Backoff::new` konfigurasyona navxweyî ya niha bikar tîne, `with_cfg` konfigurasyona zelal bikar tîne, `with_profile` ji `HardwareProfile` derxistina kûrahiya spin û yield werdigire, `for_selector_wait` ji bo rawestandina hilbijêrê bêxêr e. `spin`, `snooze`, `yield_now` rêzê pêş dixin, `is_done` raporte dike ku budce hatî qutkirin, `reset` ji nû ve dest pê dike. `set_cfg` konfigurasyona asta-xebatê qebûl dike, `active_cfg` konfigurasyona çalak vedigerîne.

Modûla `hio_queue::park` ya `wait`, `wait_timeout`, `wake_one`, `wake_all` li ser `AtomicU32` kar dikin. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` û `park_until` peyda dike.

### Rêya rêzika xav

`RawQueue` `Item` û `IS_BOUNDED` diyar dike, û vê rêyan peyda dike:

- `unsafe try_push_ptr`: ji nîşanderê elementekê digihîne, dema serkeftî ye xwedîbûnê bo rêzikê derbas dike.
- `unsafe try_push`, `unsafe try_push_one`: bi nirxê birîndir dike, dema serkeftinê neyê nirxa orînal vedigerîne; rexnegir divê hilberînerê destûrdayî yê vê rêzikê be. `try_push_one` tenê carekê lêkolîn dike: giringa biqewimî derhewer serkeftinê naşîne, spinê berevî yê qewimanê giringê ya şandevanê rawestandî naperavêje, ji bo şandina asînkronek û `try_send` budceya dubarexwestinê bi xwe kontrol dike.
- `unsafe try_pop`, `unsafe try_pop_final`: elementê derdixe; rexnegir divê xerîvê destûrdayî yê vê rêzikê be, ya dawî ji bo rêya rawestandin û hilbijartina dubare-xwendinê ye.
- `len`, `cap`, `is_empty`, `is_full`: dirêjahî û kapasîteyê lêkolîn dike, `cap` a rêzika bê-sînor `None` vedigerîne.

`RawSelectQueue` `Token` û `CLAIM_ON_SELECT` zêde dike, û peyda dike:

- `unsafe try_select`: hewl dide elementa xwendbar a dinê hilbijêre û token vedigerîne; gava `CLAIM_ON_SELECT` rast be bi hev re cihê slotê jî qebûl dike.
- `unsafe read_token`: bi tokenê elementê derdixe.
- `unsafe drop_token`：tokenên cih-xwerû yên hîn nehatine xwendin davêje; dema `CLAIM_ON_SELECT` rast be, divê were gazîkirin.

`MpmcRing`、`OneMpmc`、`MpmcSeg` û `MpmcShardSeg` de `CLAIM_ON_SELECT` rast e; di pêkanînên mayî de tune ye.

`CachePad<T>` nirxan li gorî rêza cache-ê hevaheng dike; bi `CachePad::new` tê avakirin; qadên wê yên weşê nirxê hundirîn rasterast hilgirin.

### Çawiya di navbera pêvajoyan de

`OsSharedPark` rêzbûnên `wait_u32`、`wake_one` û `wake_all` yên `hio_trait::SharedPark` pêk tîne. macOS bi `dlsym` `os_sync_wait_on_address` analîz dike; Linux `FUTEX_WAIT_BITSET` û dema dawî ya saeta yekparê bikar tîne; Miri tabloyeke hundirî pêvajoyê bikar tîne; pergalên din `Unsupported` vedigerînin. Tabloya hundirî pêvajoyê li gorî hash-a navnîşanê quncikan çêdike; `wake_one` hemû quncikê radizîne; çawi yên din ên di heman quncikê de piştî kontrolkirina nirxên xwe dîsa radiwestin; navnîşanên li hev nakok gazîkirina xwe winda nakin.

`ShmParkTable<BUCKET>` tabloyeke hejmarî ya çawiyan e ku di serê herêma parvekirî de cih digire û `magic`、`region_hash` û `wait_cnt_li` dihewîne; `init_in_place(region_hash)` destpêkirinê temam dike. Di her quncikê de, epoch-a dorvegerê di 16 bitên jorîn de û hejmara çawiyan a epoch-a heyî di 16 bitên jêrîn de tê hilanîn. Çawiya di navbera pêvajoyan de li Windowsê li gorî `epoch & 15` di navbera 16 semaforên bi nav de diguhere; navnîşanên cuda di heman quncikê de gazîkirina hev nestizdin.

`ShmParkCtx::new(table, base_addr)` tabloya çawiyan bi bingeha nexşandina pêvajoya heyî ve girêdide; `rel_offset` navnîşana atomî veguherîne ofseta di nav nexşandinê de. Li Windowsê, ev kontekst handle-ên semaforên bi nav ên ji bo çawiya di navbera pêvajoyan de vekirî dihewîne; dema kontekst tê hilweşandin hemû bi `CloseHandle` têne girtin; êdî cache-ya mayînde ya di asta pêvajoyê de tune ye.

### Xeleka bîra parvekirî û avahiya rûpelan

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

Ji bo guhertoya temam û karbar, binêre `examples/shm_ring.rs`.

Bingeha herêma parvekirî ya `ShmSpscRing` û `ShmMpscRing` divê herî kêm 128 bytean hevaheng be; `ShmRingHdr`、`ShmProducerLine` û `ShmConsumerLine` bi rêzê li ofsetên 0、128 û 256 cih digirin. Tîpa hêmanên her du xelekan `Copy` dixwaze; `ShmPagedSlab` `ShmPlain` dixwaze, ango tîpeke `Copy` bê padding, bê nîşander û ku her pola bitan derbasdar be; skaler û array jixwe hatine pêkanîn. `usize` û `isize` bi heman firehiya peyvê ya her du aliyan tên bikaranîn; di parvekirina di navbera arkîtekturan de divê tîpên bi firehiya diyarkirî bên bikaranîn.

Strukturên xwerû yên bi `#[repr(C)]` dikarin, dema qadên wan bê padding bin, bi xwe bên pêkanîn:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Qadên nêzîk bi hev ve hatine rêzkirin, bê padding; hemû pola bitan ên hejmaran derbasdar in.
unsafe impl ShmPlain for Row {}
```

Avakirin û pêvekirin:

- `required_byte_len(cap)` hejmara rast a byteyan vedigerîne.
- `init_in_slice` di slice-ekî ku tê nivîsandin de destpêkirinê pêk tîne.
- `unsafe init_raw` li ser pointera nexşandina xav destpêkirinê pêk tîne.
- `unsafe attach_raw` û `unsafe attach_shm` li ser nexşandineke jixwe destpêkirî pêvekirinê pêk tînin; `attach_shm` `hio_trait::ShmRegion` werdigire.

`ShmSpscRing` `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full` û `cap` pêşkêş dike. `ShmMpscRing` `try_push`、`try_pop`、`len`、`is_empty` û `cap` pêşkêş dike.

Xeleka SPSC rewşên hilberîner û xerîdar ji hev veqetîne û ji bo her pêvajoya kar ku PID-yeke xwe heye, bikaranîna xelekeke cuda guncaw e. Xeleka MPSC ferz dike ku hilberîner bi hev re bawer in: heke hilberîner piştî bidestxistina `tail` û berî weşandina `slot.turn` hilweşe, xerîdar dê di wê cihê neqediyayî de raweste.

`ShmPagedSlab<T: ShmPlain>` di herêmeke sabît û ji berê ve nexşandî de cih veqetîne û `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` û `for_each_live` pêşkêş dike.

Heke closure-a `update` panîkekê bike, cih vedigere rewşa `TAG_LIVE` ya berî nûvekirinê; bar (payload) nayê guhertin û handle-ya kevn hîn jî derbasdar dimîne. Cihên veqetandî bitên bitmapê yên ku ji ber `free`-eke dereng bi xeletî hatine paqijkirin, rast dikin.

Heke aliyê nivîsandinê di nîvê `alloc` an `update` de hilweşe, ew cih dê her dem di rewşa nivîsandinê de bimîne: `free`、`update` û `try_read_snapshot` li ser wê hemû têk diçin û cih dê careke din neyê veqetandin. Sînorên hilweşînê yên aliyê xelekê di belgeya modûlê ya `src/shm_ring.rs` de hatine nivîsandin; ev yek jî sînorê aliyê slab e.

Rewşa cihan bi `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE` û `TAG_RETIRED` tê nîşankirin; piştî ku nifş digihîje `SHM_GEN_MAX`, cih bi temamî tê teqawidkirin. `ShmHandle` hejmarê rûpelê、hejmarê cihê û nifşê di xwe de digire û `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` û `from_u64` pêşkêş dike.

`ShmError` `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` û `SlabFull` dihewîne. `ShmSlabHdr` avahiya serê slab e ku derve tê weşandin; avahiya cihan derve nayê weşandin.

## Hûrguliyên nirxandina performansê

${ ./bench/detail.md }
