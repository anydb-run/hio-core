# hio_queue

Lágalausar raðar og gósluminna deiling milliplósa í hio keyrslutíma. Þær veita takmarkaða hringa, gátt með þulur 1, ótakmarkaða hlutararar og hringa og síðublöð á deildri gósluminnavistun. Vekjahlutinn veitir þristillingarmerki, topólgíuskinna aftreksstillingu, heimilisstaðabíð innan prós og milliplósa futex- og wait-on-address hreyfara.

Raðarnar sjálfar nota eingöngu atómaaðgerðir; bíð og vekja fer fram með kerfisviðbótum kerfisins, og á kerfum án heimilisstaðabíðarfrumstefna fæst aftur á skilyrðisbreyta-bokkafla innan prós. Hringar, einingasstaðir og hlutararar innan prós falla allar undir `RawQueue` inntaksflokk, og val- og bíðalógík þarf ekki að greina á milli raðartega.

## Aðgerðarmælingar

${ ./bench.md }

## Kjarnaeiginleikar

- Birgðalinuskipting: `CachePad` jafnar með birgðalinu markkerfisins (x86_64, aarch64, arm64ec, powerpc64 eru 128 bágar), framleiðandi- og notandahöndir á ólíkum línur til að forðast falska samnotkun.
- Takmarkaðir hringar: slóðaröð `SpscRing`, `MpscRing`, `MpmcRing` lögð eftir eigin geymslufærni, tíðnúmer sleppa ónotuðum endaálfum í hverri umferð, framleiðandi les ekki notandahönd á hröðlestra. `SpscRing` og `LazySpscRing` styðja fjölsmásöfnun og -töku, `MpscRing` styður fjölsmátöku; `LazySpscRing` skilar slóðminni ekki fyrir fyrstu skrif.
- Einingargátt: `OneSpsc` notar einn slóð og atóms stillibréð, `OneMpsc`, `OneMpmc` nota tvo slóði og tíðnúmer; eigin geymslufærni fastsett á 1, geymsla innfelld, engin geymslupóstskrift.
- Hlutararar: geymslufærni `SpscSeg`, `MpscSeg`, `MpmcSeg` er ómarkað, boð skipuð í blokkir, lesnar blokkir fara í varamannbuð, í stöðugri stöðu er geymslupóstur ekki endurtekin.

  Hver slóð í blokk bærir `WRITE`, `READ`, `DESTROY` stöðu, síðasti lesandinn endurheimtir heila blokkina.

  Framleiðandi tekur tíðnúmer með CAS; framleiðandi sem tekur síðsta ígengjanlega slóð í blokk setti eftirfarandi blokk áður en gildið er ritað, svo lestrari finnur ekki endurheimta blokk.

  Notendur `MpscSeg` lesa eingöngu birta slóði; notendur `MpmcSeg` taka fyrst tíðnúmer og bíða svo viðkomandi framleiðanda um að skrifa gildið.

  Ómarkað MPMC hefur einnig `MpmcShardSeg` með framleiðandahleiptunum: hver leið er sjálfstæð hlutarari, hver heldur heilu endurheimtarreglu, framleiðendur og notendur keppa ekki lengur um sömu tíðnúmerlinu, notendur skoða aðeins notuðar leiðir samkvæmt `used` bitamynstri.

  Leiðir settar í efnahagslegri röð, hver varðbergir aðeins fáa varamenn blokk; ónotuðar leiðir skila ekki boðablokkum.
- Vækjamerki: `AwakeFlag` heldur utan um `IDLE`, `NOTIFIED`, `AWAKE` þrjá stöðuna; `mark_notified` skilar strax þegar markmið er þegar vaknað, bíður þess að áhöfn vakningarfalli niður þegar annarra vakning er á ferðum, afturkall og endurheimt og boð kerfisviðbót, `reset_to_idle` skilar vakning sem keppir við svefn til að forðast tapuðri vakning.
- Sameiginleg svefnhlið: `SleepGate` felur hliðarstöðu, birgðalinupyllingu og `light_barrier` / `heavy_barrier` pörum saman í einu, fyrir vali, kjarna keyrslutíma og UI hring. Staður eru `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: eftir áhöfn stöðvast fyrst í `PENDING`, aðeins stillt í `SIGNALED` við vel_txtáka vakningu, mistök skila aftur í `ARMED`, svo hlut sem sér áhöfn á ferðum bíður þess að falli niður í stað þess að telja óveitta vakningu boðaða. `AwakeFlag` afturkallar `NOTIFIED` bita við mistekna vakningu, endurprófun er ekki högguð af eigin síðasta merki.
- Eina sinnum gátt: `oneshot` birtir gildi og vakningu með einu `fetch_or`, móttakandi les einu sinni til að taka; ósamhæfður vaki innfelldur, endurtekning endurgreiningar skilar ekki endurhlífu, styður ósamhæfða endurgreiningu, aóttækja móttöku, móttakenda hættingu og drop-undirstaða lokun.
- Aftreksstilling og bíð: `Backoff` og `BackoffCfg` framí gangi með spuna og gjörðum tvo stiga fjárlögum, sjálvgildi valin eftir kerfi og fjölda CPU, `set_cfg` getur yfirfarið heimilisstaðarstillingu. `park` moduli veitir innan prós `wait`, `wait_timeout`, `wake_one`, `wake_all` og `Doorbell` með pöruðum ósamhverfum vörðum.
- Gullraðar inntaksflokk: `RawQueue` sameinar smá, töku, lengd og geymslufærnislestra; `RawSelectQueue` notar `try_select` til að taka token, `read_token` til að færa eininga, MPMC útfærslur bera slóð í valiðöð.
- Gullminnshöfuðs röðunarfingraf reiknað með staðbundnum FNV-1a, gullhringar og slábar nota ekki hásunareiningu; `ihash` aðeins notuð fyrir Windows nefndra signalum bibord varðberg.
- Tvörfars bíð: `OsSharedPark` útfærir `SharedPark` úr [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs), macOS notar `os_sync_wait_on_address`, Linux notar `FUTEX_WAIT_BITSET` og einvísi klukku frestungu. `ShmParkTable` og `ShmParkCtx` setja bibordatöfluna í deilda vistun og umreikna afvik eftir vistunargrunni.
- Gullminnashringar og slábar: `ShmSpscRing`, `ShmMpscRing` framreiða innri vísa sem bágavíkvir frá vistunargrunni, geta tengst á mismunandi sýnilegum heimilisstöðum í mismunandi prósum; `ShmPagedSlab` veitir snapshotted les með fastum síðum, bitamynstrum og kynslóðaráætlunum.

## Eiginleikasigli

- `default`: virkjar bæði `std` og `shm`.
- `std`: virkjar í afleiðingu `hio_trait/std`, `thiserror?/std`, `libc` og (aðeins Windows markmiðs) `ihash`. Bætir við heimilisstaðabíð innan prós og dyrklokkann (`park`, `Doorbell`, `OsSharedPark`), `oneshot` eina sinnum gátt, `ShmError` til `std::io::Error` umreikningu og CPU fjölda skynjun aftreksstillings; Windows nefndra signalum bibord notar `ihash`.
- `shm`: Kvektið á `thiserror`. Nýir: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` og `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Opnar líka `std`. Nýir þráðaloklar bakka- og inflight-lestar-teljarar (`spin_stat::Stats`, `take` og `record_*`), sem mæliverkfæri geta notað til að skila bíðtíma til þræða; vali-teljarar eru í `hio_chan::spin_stat`. Slökkt sem sjálfgefið, opnunin bætir nokkrum skipunum í hvert bakka-skref.

Þegar `std` er slökkt (`--no-default-features`) er heildarpakki kompið sem `#![no_std]` + `alloc`: ferlisinnri hringir, einholus-öskur, skorðaðar öskur, `Backoff`, `AwakeFlag` og `ShmParkTable`/`ShmParkCtx` eru enn í boði, geislunarskeið bakkans deyr í `core::hint::spin_loop()`, varnargirðingar byggja á hreinu hardware `fence`; `park`, `Doorbell`, `OsSharedPark` og `std::io::Error` umbreyting eru fjarlægð. Ef `shm` er einnig slökkt eru deildarminni-hringir, deildarminni-slabb, `ShmError` og `thiserror` skuldur fjarlægð, og skuldtréinn inniheldur ekki `std`, `libc` né `windows-sys`.

## Skráarröðun

Aðeins útfærslur sem eru tilvilnaðar úti eftir slemböð halda `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); aðrar hlutar eru einkaræmar, opnar hlutir eru flöt-útfærðir frá crate rót.

- `src/lib.rs`: Hluta-tilvísunir, eiginleika-hliðar og opnar útfærslur.
- `src/raw.rs`: `RawQueue` og `RawSelectQueue` eiginleikar.
- `src/pad.rs`: Geymslulið-stillingarpakki `CachePad`.
- `src/lap.rs`: Biðnúmer-útreikningur og holamöppun fyrir takmarkaða hringi.
- `src/heap.rs`: Geymslu-uppgvörun samþjöppun undir glibc, til að forðast `malloc_trim` við hverja frjálsun.
- `src/shm_util.rs`: Hjálparhlutar fyrir stillingu, röðunarútreikning og mörk-afreiking deildarsviðs.
- `src/spsc_ring.rs`: Takmarkaður SPSC hringur og seinkuð-úthlutanir útgáfa.
- `src/mpsc_ring.rs`: Takmarkaður MPSC hringur.
- `src/mpmc_ring.rs`: Takmarkaður MPMC hringur.
- `src/turn_ring.rs`: Sameiginlegur biðnúmer-hringur fyrir `MpscRing` og `MpmcRing`, innri tegund, ekki opinn.
- `src/seg_spare.rs`: Varablaða-pöllur `SparePool` og blað-samþykkt `SpareBlock` fyrir skorðaðar öskur, innri tegund.
- `src/one.rs`: SPSC, MPSC og MPMC öskur með getu 1.
- `src/seg_spsc.rs`: Ótakmarkað SPSC skorðaöskur.
- `src/seg_mpsc.rs`: Ótakmarkað MPSC skorðaöskur, ein biðnúmer-köðva, þversjóðenda almennur FIFO.
- `src/seg_shard.rs`: Sameiginleg geigamálin fyrir MPSC og MPMC geiguöskur: þræðageigageymsla, seinkuð uppsetningartafla, fyrstu uppsetningarkeppni, varablaða-uppgvörun, bítamynstraskoðun og eyðingin (`std` eiginleiki).
- `src/seg_mpsc_shard.rs`: Ótakmarkað MPSC geiguútgáfa eftir þróun þræði, hver geigur með eigin `MpscSeg`, FIFO innan þræðar, óskipaður á milli þræða (`std` eiginleiki).
- `src/seg_mpmc.rs`: Ótakmarkað MPMC skorðaöskur, ein biðnúmer-köðva, þversjóðenda almennur FIFO.
- `src/seg_mpmc_shard.rs`: Ótakmarkað MPMC geiguútgáfa eftir þróun þræði, hver geigur með eigin `MpmcSeg`, notandi skoðar alla geiga; FIFO innan þræðar, óskipaður á milli þræða (`std` eiginleiki).
- `src/awake.rs`: Þriggja-stöðu vaknarmerki.
- `src/sleep_gate.rs`: Svefn-hliður `SleepGate`, með í-gangandi viðurkenningarstöðu `PENDING`.
- `src/oneshot.rs`: Eina-gildi handtaka `OneshotTx`, `OneshotRx` og `oneshot` (`std` eiginleiki).
- `src/backoff.rs`: Spunni- og geislunsbakki.
- `src/park.rs`: Ferlisinnri slóðbúð, vöknun og hringipæla (`std` eiginleiki).
- `src/barrier.rs`: Minnivarnargirðingar við vöknunarja, í fjögurjum hópum.
  - Ósamhverf pörun: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Þegar Linux skráir hröðvökuð `membarrier` er engin hardware varnargirðing á hitaleið; Vindur notar `compiler_fence` ásamt köldu leið `FlushProcessWriteBuffers`; `light_barrier_free` segir til um hvort létti helmingur sé án hardware varnargirðinga, til að kalli geti valið á milli tveggja mæla.
  - Samhverf SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Prófunarhjálpar eftir RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Bíðvarnargirðing: `park_fence`.
- `src/park_shared.rs`: Þverskref `SharedPark` stjórn (`std` eiginleiki) og shared bíðtafla án `std`.
- `src/shm_ring.rs`: Deildarminni SPSC og MPSC hringir (`shm` eiginleiki).
- `src/shm_slab.rs`: Deildarminni skraðslabb (`shm` eiginleiki).
- `src/spin_stat.rs`: Þráðaloklar bakka- og inflight-lestar-teljarar (`spin-stats` eiginleiki).
- `src/error.rs`: `ShmError` (`shm` eiginleiki).

## Notkun og viðmót

Allir hringir, einrými og deildaröðir innan ferlis eru skiptir `hio_queue::RawQueue`. Innsendingar- og útsendingarmarkir eru `unsafe`: köllandi þarf að tryggja að hver röð hafi aðeins leyfilega fjölda framleiðenda og neytenda — SPSC einn framleiðandi einn neytandi, MPSC fjölframerleiðandi einn neytandi, MPMC frjálsur fjöldi. `len`, `cap`, `is_empty` og `is_full` eru einnfelds lyklar, öruggir að deila. `MultiProducer` og `MultiConsumer` merktar röðir leyfa fjölframerleiðendur eða fjölneytendur, hágóða leiðir takmarka klónun markahenda eftir þessu. `LazySpscRing` sér um `RawQueue` einu; aðrir takmarkaðir hringar, einrými og deildaröðir sér einnig um `RawSelectQueue`, til að veljari geti tekið tveggja skrefa lestra.

### Takmarkaðir hringar

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// ÖRGVEISLU: Þetta dæmi er eini framleiðandi og neytandi.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Fullkjaranlegt dæmi finnst í `examples/queue_basic.rs` (sýnir einnig einrými skipti og deildaröð).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` búa til röð með lógískri getu `cap`.

`SpscRing` og `LazySpscRing` veita `unsafe push_batch` og `unsafe pop_batch`, `MpscRing` veitir `unsafe pop_batch` (köllandi þarf að vera eini neytandi). SPSC `unsafe pop_batch_mapped` færist í neytandaspjall jafnvel þegar línuskiptifallið fellur (panic); úttekinn rúmi er ekki lesinn endur; línuskiptifallið má ekki hringa aftur inn í sama hring. `LazySpscRing` bíður að rúmagerð sé útbúin fram á fyrstu innsendingu; `is_allocated` tilkynnir þetta ástand.

`MpscRing` og `MpmcRing` deila innri hliðarhringi `TurnRing`, loka rúma staðsetningu eftir hliðarnúmeri, gefa út `Release` rúma stimpli með ósamhverfum spjaldstimplum (framleiðandi léttur, stöðvunshlið tungur), pörun við tómaröðleit veljara; `MpscRing` neytandahluti skrifar aðeins í sína eigin geymslu, án CAS.

### Einrými skipti og deildaröð

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// ÖRGVEISLU: Þetta dæmi er eini framleiðandi og neytandi.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` tekur ekki við getu, lógískur getu er fastur á 1, ástand og rúmi eru samþætt í gerlinum.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` búa til ótakmarkaðar röð. `push` skilar ekki mistökum, en er `unsafe`, köllandi þarf að vera eini framleiðandi; `try_pop` krefst einnig eins neytanda. `trim_spare` sleppir hlutum úr geymslu og skilar fjölda.

### Vaka, afturvið og stöðvun

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sendandi: skilar true þegar markmið er vakið (engin kerfaskoðun nauðsynleg); ef ólokað vakið er ekki lokið, hringir sendandinn sjálfur kerfaskoðun
let already_awake = flag.mark_notified();
// Markmiðslúpa: gefur út IDLE, skilar hvort keppandi vakið sé til staðar
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Fullkjaranlegt dæmi finnst í `examples/wake_backoff.rs`.

`AwakeFlag` `new` skilar `AWAKE` ástandi; `set_awake` hreinsar biðandi tilkynningu, `reset_to_idle` gefur út `IDLE` fyrir frum bið. `mark_notified` skráir vakið og tilkynnir hvort kerfaskoðun sé nauðsynleg: skilar true þegar markmið er vakið; ef aðeins `NOTIFIED` bitur, þýðir það að annar sendandi er enn í ferli — fyrst takmörkuð spúnni-gjöf, ef markmið varðar `AWAKE` telst það framselst, ef eign var töf þá endurnytja og skila false, köllandi hringir kerfaskoðun.

`BackoffCfg::new(spin_limit, yield_limit)` tilgreindur framlagur; `Backoff::new` notar núverandi heildisamstillingu, `with_cfg` notar tilviljunar samstillingu, `with_profile` tekur við `HardwareProfile` rakaðri spúnni og gjöf djúp, `for_selector_wait` er notað fyrir veljara stöðvunar bíð. `spin`, `snooze`, `yield_now` framan í röð, `is_done` tilkynnir að framlagur sé uppi, `reset` byrjar aftur. `set_cfg` yfirskrifar ferla-samstillingu, `active_cfg` skilar virkri samstillingu.

Atvik `hio_queue::park` `wait`, `wait_timeout`, `wake_one`, `wake_all` stýra `AtomicU32`. `Doorbell` veitir `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` og `park_until`.

### Grunnraðarmál

`RawQueue` skilgreinir `Item` og `IS_BOUNDED`, og veitir eftirfarandi aðgerðir:

- `unsafe try_push_ptr`: færi einn hleddi frá vísi; þegar ástæðan er virkjanlegur flytur eigandi í röð.
- `unsafe try_push`, `unsafe try_push_one`: skiptir inn með gildi, mistökum skilaði upprunalegt gildi; köllandi þarf að vera framleiðandi í röð. `try_push_one` skoðar aðeins einu skipti: fullur hringur mistakast strax, ekki spúnna-gjöf á fullri hringi fyrir innsendingarmarkið, til að óvirkjanlegur innsending og `try_send` stýri sínu eigin endurprófun framlag.
- `unsafe try_pop`, `unsafe try_pop_final`: skiptir út hleddi; köllandi þarf að vera neytandi í röð, seinna fyrir bíð og veljaleið endurskoðun.
- `len`, `cap`, `is_empty`, `is_full`: spurt um lengd og getu, ótakmarkaðar röð `cap` skilar `None`.

`RawSelectQueue` bætir við `Token` og `CLAIM_ON_SELECT`, og veitir:

- `unsafe try_select`: reynir að velja næsta lesanlegan hleddi og skilar letur; ef `CLAIM_ON_SELECT` er true klárrúmi samtími.
- `unsafe read_token`: skiptir út hleddi eftir letur.
- `unsafe drop_token`: Felltir token sem ekki hefur verið lesið úr sloti; kalla þarf þetta þegar `CLAIM_ON_SELECT` er true.

`CLAIM_ON_SELECT` er true hjá `MpmcRing`, `OneMpmc`, `MpmcSeg` og `MpmcShardSeg`; önnur útfærslur eru false.

`CachePad<T>` stillir gildi með línustærð minnisskila; búið er til með `CachePad::new` og opinberu sviðin bera innra gildið beint.

### Bið milli ferla

`OsSharedPark` útfærir `wait_u32`, `wake_one` og `wake_all` úr `hio_trait::SharedPark`. macOS leysir `os_sync_wait_on_address` með `dlsym`; Linux notar `FUTEX_WAIT_BITSET` og loka-tíma samkvæmt stöðugri klukku; Miri notar innferlaskeyti. Önnur kerfi skila `Unsupported`. Innferlaskeytið er skipt í skúffur eftir hasi adressu; `wake_one` vaktar alla skúffuna en aðrir biðjendur í skúffunni athuga aftur sitt eigin gildi og fara aftur í bið. Átök á adressum valda ekki vöktunartap.

`ShmParkTable<BUCKET>` er biðtalsfylki í upphafi sameiginlegs svæðis og inniheldur `magic`, `region_hash` og `wait_cnt_li`; `init_in_place(region_hash)` sér um upphafsstillingu. Í orði hvers skúffu eru umferðarepokið í efri 16 bitum og biðtalið fyrir núverandi epok í neðri 16 bitum. Á Windows fer bið milli ferla fram með að skipta um 16 nefndar merkingar í samræmi við `epoch & 15`; mismunandi adressur í sömu skúffu geta ekki stolið vöktun hvor annarra.

`ShmParkCtx::new(table, base_addr)` tengir biðfylkið við kortunarupphafsadressu núverandi ferils; `rel_offset` umreiknar atómadressu í fjarlægð innan kortunarinnar. Á Windows heldur samhengið handföng nefndra merkinga sem opnuð eru fyrir bið milli ferla; þegar samhenginu er eytt eru öll handföngin lokuð með `CloseHandle` og engin varanleg kortun á ferlastigi er lengur til.

### Hringur í sameiginlegu minni og síðubyggð uppbygging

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

Fullkomin og keyrsluhæf útgáfa er í `examples/shm_ring.rs`.

Upphafsadressa sameiginlegs svæðis hjá `ShmSpscRing` og `ShmMpscRing` verður að vera að minnsta kosti 128-bita stillt; `ShmRingHdr`, `ShmProducerLine` og `ShmConsumerLine` eru á fjarlægðunum 0, 128 og 256. Stakategundir í báðum hringjum þurfa að vera `Copy`; `ShmPagedSlab` krefst `ShmPlain`, þ.e. `Copy`-tegundar án padding, án vísa og þar sem allir bitamyndir eru gildir. Fylgitegundir og tölur eru þegar útfærðar. `usize` og `isize` eru notuð með sömu orðstærð hjá báðum aðilum; við deilingu milli mismunandi arkitektúra verður að nota tegundir með fasta bitastærð.

Sérsniðnar strúktúrar með `#[repr(C)]` má útfæra sjálfar ef engin padding er milli sviða:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// ÖRYGGI: Sviðin eru þétt raðuð án padding og allir bitamyndir heiltalna eru gildir.
unsafe impl ShmPlain for Row {}
```

Smíði og tenging:

- `required_byte_len(cap)` skilar nákvæmum baitafjölda.
- `init_in_slice` stillir hlutinn í ritanlegum skiva.
- `unsafe init_raw` stillir hlutinn á óvörpuðum vísi.
- `unsafe attach_raw` og `unsafe attach_shm` tengja hlutinn við þegar stillta kortun; `attach_shm` tekur `hio_trait::ShmRegion`.

`ShmSpscRing` býður `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` og `cap`. `ShmMpscRing` býður `try_push`, `try_pop`, `len`, `is_empty` og `cap`.

SPSC-hringurinn aðskilur ástand framleiðanda og neytanda og hentar þar sem einn hringur er notuður fyrir hvert starfsferil-PID. MPSC-hringurinn gerir ráð fyrir að framleiðendur treysti hver öðrum: ef framleiðandi hrynur eftir að hafa tekið `tail` en áður en hann birtir `slot.turn`, stendur neytandinn fastur í því ókláraða sloti.

`ShmPagedSlab<T: ShmPlain>` úthlutar slotum innan fyrirfram kortaðs svæðis og býður `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` og `for_each_live`.

Ef lokunin í `update` veldur panic, er slotið endurstillt í `TAG_LIVE`-ástandið frá áður en uppfærslunni var hafist; hleðsla er ekki breytt og gamlani handfangið gildir áfram. Slot sem er úthlutað leiðréttir bita í bitamyndinni sem seint kallað `free` hefur óvart hreinsað.

Ef ritandi hrynur á meðan `alloc` eða `update` er í gangi, verður slotið varanlega fast í ritstöðu: `free`, `update` og `try_read_snapshot` bregðast öll við því og slotinu verður ekki úthlutað aftur. Hrynjumörkin á hringhliðinni eru lýst í einingaskýringunum í `src/shm_ring.rs`; þetta atriði lýsir slab-hliðinni.

Slotastöður eru merktar með `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` og `TAG_RETIRED`; þegar kynslóðarnúmerið nær `SHM_GEN_MAX` er slotið varanlega sett í starfslok. `ShmHandle` pakkar síðunúmeri, slotanúmeri og kynslóðarnúmeri og býður `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` og `from_u64`.

`ShmError` inniheldur `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` og `SlabFull`. `ShmSlabHdr` er útflutt slab-höfuð; slotagerðin er ekki útflutt.

## Ítarlegar afkastamælingar

${ ./bench/detail.md }
