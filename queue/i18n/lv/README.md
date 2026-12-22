# hio_queue

hio izpildlaikas bez slēgas rindas un starpprocessu koplietotās atmiņas komponentes. Tie nodrošina ierobežotas cilpas, ietilpības 1 nodošanas, neierobežotas segmentētas rindas, kā arī koplietotās atmiņas kartējumā izvietotas cilpas un lapu slāņus. Modināšanas pusē tiek piedāvāti trīs stāvokļu karogi, topoloģiju ņemjoša atkāpšanās, procesa iekšēja adreses gaidīšana, kā arī starpprocessu futex un wait-on-address mehānismi.

Pašas rindas izmanto tikai atomāras operācijas; apstāšanās un modināšana notiek ar platformas sistēmuzsaukumiem, bet sistēmās, kurās nav adreses gaidīšanas primitīvu, tiek izmantota procesa iekšējā nosacījuma mainīgo kausu tabula. Procesa iekšējās cilpas, vienas šūnas un segmentētās rindas vienoti realizē saskarni `RawQueue`, tāpēc selektoram un gaidīšanas loģikai nav jāatšķir konkrētais rindas veids.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās īpašības

- Kešlīniju izolācija: `CachePad` izlīdzina datus atbilstoši mērķa arhitektūras kešlīnijai (x86_64, aarch64, arm64ec un powerpc64 — 128 baiti), tādējādi ražotāja un patērētāja kursori atrodas dažādās līnijās un tiek izvairīts no šķietamās koplietošanas.
- Ierobežota cilpa: `SpscRing`, `MpscRing` un `MpmcRing` šūnu masīvi tiek izvietoti atbilstoši loģiskajai ietilpībai; numuri izlaiž katras aplī neizmantotās beigu pozīcijas, un ražotājs ātraajā ceļā nelasa patērētāja kursoru. `SpscRing` un `LazySpscRing` atbalsta masveida ievietošanu un izņemšanu, bet `MpscRing` — masveida izņemšanu; `LazySpscRing` pirms pirmās ierakstīšanas nealokē šūnu atmiņu.
- Vienas šūnas nodošana: `OneSpsc` izmanto vienu šūnu un atomāru stāvokļa vārdu, bet `OneMpsc` un `OneMpmc` — divas šūnas un numurus; loģiskā ietilpība ir fiksēta un vienāda ar 1, dati tiek glabāti inline, un kaudzes atmiņa netiek alokēta.
- Segmentētā rinda: `SpscSeg`, `MpscSeg` un `MpmcSeg` ietilpībai nav augšējās robežas; ziņas tiek organizētas blokos, un izlasītie bloki nonāk rezerves pulkā, tādēļ stabilā stāvoklī alokators netiek atkārtoti izsaukts.

  Katram bloka iekšējam slotam ir stāvoklis `WRITE`, `READ` vai `DESTROY`, un pēdējais lasītājs atbrīvo veselu bloku.

  Ražotājs ar CAS pieprasa numuru; ražotājs, kurš pieprasa pēdējo pieejamo slotu blokā, pirms vērtības ierakstīšanas uzstāda nākamo bloku, tāpēc patērētājs, meklējot nākamo bloku, neizlaiž jau atbrīvotu bloku.

  `MpscSeg` patērētājs lasa tikai publicētos slotus; `MpmcSeg` patērētājs vispirms pieprasa numuru un pēc tam gaida, līdz attiecīgais ražotājs tajā ieraksta vērtību.

  Neierobežotam MPMC ir arī pēc ražotāja pavedieniem sadalīta `MpmcShardSeg`: katrs joslas ceļš ir neatkarīga segmentētā rinda ar pilnu atbrīvošanas protokolu, tādēļ ražotāji un patērētāji vairs nekonkurē par vienu un to pašu numuru rindu, bet patērētāji, izmantojot `used` bitu karti, skenē tikai izmantotās joslas.

  Joslas tiek izveidotas pēc vajadzības, un katrā tiek kešotas tikai dažas rezerves bloku vienības; neizmantotajās joslās ziņu bloki netiek alokēti.
- Modināšanas karogs: `AwakeFlag` uztur trīs stāvokļus — `IDLE`, `NOTIFIED` un `AWAKE`; `mark_notified` gadījumā, kad mērķis jau ir modināts, nekavējoties atgriežas; ja tiek konstatēts, ka cita modināšana vēl ir ceļā, vispirms tiek gaidīts pieprasījuma pabeigums, bet, ja tas tiek atsaukts, pieprasījums tiek atkārtots un izsaukts sistēmuzsauciens; `reset_to_idle` atgriež modināšanu, ar ko notiek sacensība par aizmigšanu, tādējādi novēršot modināšanas zudumu.
- Vienota miega vārtu sistēma: `SleepGate` apvieno vārtu stāvokli, kešlīnijas papildināšanu un `light_barrier` / `heavy_barrier` pārus vienā vietā, lai tos varētu izmantot selektors, izpildlaika kodols un UI cikls. Stāvokļi ir `IDLE`, `ARMED`, `PENDING` un `SIGNALED`: pēc pieprasījuma sākumā tiek gaidīts stāvoklis `PENDING`; tikai pēc sekmīgas modināšanas tas tiek mainīts uz `SIGNALED`, bet neveiksmes gadījumā — atpakaļ uz `ARMED`. Tādēļ puse, kas redz ceļā esošu pieprasījumu, gaida tā pabeigumu, nevis uzskata nesūtītu modināšanu par jau paziņotu. `AwakeFlag` neveiksmīgas modināšanas gadījumā atsauc `NOTIFIED` bitu, lai nākamais mēģinājums netiktu bloķēts ar iepriekšējo atzīmi.
- Vienreizēja nodošana: `oneshot` ar vienu `fetch_or` publicē vērtību un modina; saņēmējs to var saņemt ar vienu lasījumu. Asinhronie modinātāji tiek glabāti inline, un atkārtota aptauja nerada atkārtotu klonēšanu; tiek atbalstīta asinhrona aptauja, nebloķējoša saņemšana, saņēmēja atteikšanās un aizvēršana, pamatojoties uz drop.
- Atkāpšanās un apstāšanās: `Backoff` un `BackoffCfg` virzās uz priekšu, izmantojot divu līmeņu budžetu — spinēšanu un procesa atdošanu; noklusējuma vērtības tiek izvēlētas atbilstoši arhitektūrai un pieejamo CPU skaitam, bet `set_cfg` ļauj pārrakstīt globālo konfigurāciju. `park` modulis nodrošina procesa iekšējus `wait`, `wait_timeout`, `wake_one` un `wake_all`, kā arī `Doorbell` ar atbilstošiem asimetriskajiem barjeriem.
- Rūpnieciskā rindas saskarne: `RawQueue` vienoti nodrošina ievietošanu, izņemšanu, garuma un ietilpības pārbaudi; `RawSelectQueue` ar `try_select` iegūst žetona numuru un ar `read_token` pārvieto elementus, bet MPMC realizācija select posmā rezervē šūnu.
- Koplietotās atmiņas galvenes izkārtojuma pēdasprants tiek aprēķināts ar lokālo FNV-1a; koplietotajām cilpām un slāņiem hash bibliotēka netiek izmantota; `ihash` tiek izmantots tikai Windows nosaukto semaforu gaidīšanas tabulas kešatmiņai.
- Starpprocessu gaidīšana: `OsSharedPark` realizē [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) saskarnes `SharedPark`; macOS izmanto `os_sync_wait_on_address`, bet Linux — `FUTEX_WAIT_BITSET` un monotono pulksteņa beigu laiku. `ShmParkTable` un `ShmParkCtx` ievieto gaidīšanas skaita tabulu koplietotajā kartējumā un aprēķina ofsetus attiecībā pret kartējuma bāzes adresi.
- Koplietotās atmiņas cilpas un slāņi: `ShmSpscRing` un `ShmMpscRing` iekšējos rādītājus izsaka kā baitu ofsetus attiecībā pret kartējuma bāzes adresi, tādēļ tos var pievienot dažādu procesu dažādām virtuālajām adresēm; `ShmPagedSlab` izmanto fiksētas lapas, bitu karti un paaudžu seqlock, lai nodrošinātu momentuzņēmuma lasīšanu.

## Funkciju vārti

- `default`: vienlaikus ieslēdz `std` un `shm`.
- `std`: vienlaikus ieslēdz `hio_trait/std`, `thiserror?/std`, `libc` un (tikai Windows mērķiem) `ihash`. Tiek pievienota procesa iekšējā adreses gaidīšana un zvans (`park`, `Doorbell`, `OsSharedPark`), `oneshot` vienreizējā nodošana, `ShmError` pārveidošana par `std::io::Error`, kā arī atkāpšanās konfigurācijas noteikšana pēc CPU skaita; Windows nosaukto semaforu gaidīšanas tabulā tiek izmantots `ihash`.
- `shm`: ieviest `thiserror`. Pievienot `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` un `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: vienlaikus iespējot arī `std`. Pievienot lokālus pavediena atkāpšanās un inflight lasīšanas skaitītājus (`spin_stat::Stats`, `take` un `record_*`), lai mērīšanas rīki varētu gaidīšanu piesaistīt konkrētam pavedienam; selektora skaitītāji atrodas `hio_chan::spin_stat`. Pēc noklusējuma atspējots; iespējojot, katra atkāpšanās solī tiek izpildītas vēl dažas instrukcijas.

Atspējojot `std` (`--no-default-features`), visa pakotne tiek kompilēta ar `#![no_std]` + `alloc`: procesa iekšējie cikli, vienas šūnas rindas, segmentētās rindas, `Backoff`, `AwakeFlag` un `ShmParkTable`/`ShmParkCtx` joprojām ir pieejami; atkāpšanās atdošanas posms tiek samazināts līdz `core::hint::spin_loop()`, bet barjeras izmanto tikai aparatūras `fence`; `park`, `Doorbell`, `OsSharedPark` un `std::io::Error` pārveidošana tiek noņemti. Atspējojot arī `shm`, tiek noņemti koplietotās atmiņas cikli, koplietotās atmiņas slab, `ShmError` un atkarība no `thiserror`; šādā gadījumā atkarību kokā nav `std`, `libc` un `windows-sys`.

## Failu izkārtojums

`pub mod` tiek saglabāts tikai tajās implementācijās, uz kurām ārēji atsauce pēc ceļa (`backoff`, `barrier`, `park`, `spin_stat`); pārējie moduļi ir privāti, un publiskie elementi tiek vienoti izvesti no crate saknes.

- `src/lib.rs`: moduļu deklarācijas, funkcionalitātes slēdži un publiskā izvešana.
- `src/raw.rs`: `RawQueue` un `RawSelectQueue` traiti.
- `src/pad.rs`: `CachePad` apvalks, kas nodrošina kešlīnijas izlīdzināšanu.
- `src/lap.rs`: ierobežota cikla numuru aprēķini un šūnu kartēšana.
- `src/heap.rs`: glibc atbalstīta kaudzes atgūšanas apjoma samazināšana, lai izvairītos no `malloc_trim` izsaukšanas pēc katras atbrīvošanas.
- `src/shm_util.rs`: palīgfunkcijas koplietotās zonas izlīdzināšanai, izvietojuma aprēķināšanai un robežu pārbaudei.
- `src/spsc_ring.rs`: ierobežots SPSC cikls un slinkās allokācijas variants.
- `src/mpsc_ring.rs`: ierobežots MPSC cikls.
- `src/mpmc_ring.rs`: ierobežots MPMC cikls.
- `src/turn_ring.rs`: `MpscRing` un `MpmcRing` kopīgais numuru cikls; iekšējs tips, kas netiek izvests ārpus moduļa.
- `src/seg_spare.rs`: segmentētās rindas rezerves bloku baseins `SparePool` un bloku protokols `SpareBlock`; iekšēji tipi.
- `src/one.rs`: SPSC, MPSC un MPMC rindas ar ietilpību 1.
- `src/seg_spsc.rs`: neierobežota SPSC segmentētā rinda.
- `src/seg_mpsc.rs`: neierobežota MPSC segmentētā rinda ar vienu numuru ķēdi un globālu FIFO starp ražotājiem.
- `src/seg_shard.rs`: MPSC un MPMC atsevišķo rindu kopīgais joslu mehānisms: pavedienu joslu kešatmiņa, slinka tabulas instalēšana, konkurence pirmās instalēšanas laikā, rezerves bloku atgūšana, bitu vektoru skenēšana un iznīcināšana (`std` funkcionalitāte).
- `src/seg_mpsc_shard.rs`: neierobežotas MPSC rindas variants, kas sadalīts pēc ražotāja pavedieniem; katrai joslai ir sava `MpscSeg`; viena pavediena ietvaros — FIFO, starp pavedieniem — neordenēts (`std` funkcionalitāte).
- `src/seg_mpmc.rs`: neierobežota MPMC segmentētā rinda ar vienu numuru ķēdi un globālu FIFO starp ražotājiem.
- `src/seg_mpmc_shard.rs`: neierobežotas MPMC rindas variants, kas sadalīts pēc ražotāja pavedieniem; katrai joslai ir sava `MpmcSeg`; patērētājs skenē visas joslas; viena pavediena ietvaros — FIFO, starp pavedieniem — neordenēts (`std` funkcionalitāte).
- `src/awake.rs`: trīs stāvokļu modināšanas karogs.
- `src/sleep_gate.rs`: miega vārti `SleepGate` ar gaidīšanas pārņemšanas stāvokli `PENDING`.
- `src/oneshot.rs`: vienreizēja vienas vērtības nodošana — `OneshotTx`, `OneshotRx` un `oneshot` (`std` funkcionalitāte).
- `src/backoff.rs`: pašgriešanās un atkāpšanās.
- `src/park.rs`: procesa iekšēja adreses gaidīšana, modināšana un zvans (`std` funkcionalitāte).
- `src/barrier.rs`: modināšanas robežas atmiņas barjeras, kas sadalītas četrās grupās.
  - Asimetriskie pāri: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux, reģistrējot expedited `membarrier`, karstajā ceļā neizmanto aparatūras barjeras, bet Windows izmanto `compiler_fence` un aukstajā ceļā — `FlushProcessWriteBuffers`; `light_barrier_free` norāda, vai lokālā vieglā puse neizmanto aparatūras barjeras, lai izsaukējs varētu izvēlēties starp abiem protokoliem.
  - Simetriskie SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pēc RMW veicamās pārbaudes palīgfunkcijas: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Apstāšanās barjera: `park_fence`.
- `src/park_shared.rs`: starpprocessu `SharedPark` dzinējs (`std` funkcionalitāte) un koplietotā gaidīšanas tabula bez `std`.
- `src/shm_ring.rs`: koplietotās atmiņas SPSC un MPSC cikli (`shm` funkcionalitāte).
- `src/shm_slab.rs`: koplietotās atmiņas segmentētais slab (`shm` funkcionalitāte).
- `src/spin_stat.rs`: lokālie pavediena atkāpšanās un inflight lasīšanas skaitītāji (`spin-stats` funkcionalitāte).
- `src/error.rs`: `ShmError` (`shm` funkcionalitāte).

## Izmantošana un saskarnes

Katrs procesā iekšējais cilpas, vienas šūnas un segmentētais rinda implementē `hio_queue::RawQueue`. Ieliešanas un izņemšanas galapunktu metodes ir `unsafe`: izsaukējam jānodrošina, ka katrai rindai ir tikai atļautais ražotāju un patērētāju skaits — SPSC: viens ražotājs un viens patērētājs, MPSC: vairāki ražotāji un viens patērētājs, MPMC: jebkurš skaits. `len`, `cap`, `is_empty` un `is_full` ir tikai lasāmi kursori, kurus var droši koplietot. `MultiProducer` un `MultiConsumer` marķē rindas, kurās ir atļauti vairāki ražotāji vai patērētāji; augstāka līmeņa kanāli, pamatojoties uz tiem, ierobežo galapunktu rokturu klonēšanu. `LazySpscRing` implementē tikai `RawQueue`; pārējās ierobežotās cilpas, vienas šūnas rindas un segmentētās rindas implementē arī `RawSelectQueue`, lai izvēles modulis varētu divos posmos iegūt datus.

### Ierobežotā cilpa

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// DROŠĪBA: šajā piemērā ir tikai viens ražotājs un viens patērētājs.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Pilnu, darbojošos versiju skatiet `examples/queue_basic.rs` (tajā parādīta arī vienas šūnas nodošana un segmentētā rinda).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` un `MpmcRing::new(cap)` rada rindas ar loģisko ietilpību `cap`.

`SpscRing` un `LazySpscRing` nodrošina `unsafe push_batch` un `unsafe pop_batch`, bet `MpscRing` nodrošina `unsafe pop_batch` (izsaukējam jābūt vienīgajam patērētājam). SPSC `unsafe pop_batch_mapped` pat tad, ja kartēšanas slēdzenis izraisa panic, turpina virzīt patērētāja kursoru; jau izņemtas šūnas netiek nolasītas atkārtoti. Kartēšanas slēdzenis nedrīkst atkal izsaukt vienu un to pašu cilpu. `LazySpscRing` pirms pirmās ierakstīšanas nealokē šūnu masīvu; `is_allocated` norāda šo stāvokli.

`MpscRing` un `MpmcRing` kopīgi izmanto iekšējo numuru cilpu `TurnRing`, kas pēc numura nosaka šūnas vietu; elementus publicē ar `Release` šūnas zīmogu un asimetriskiem barjeriem (ražotājam — viegla barjera, stāvināšanas pusē — smaga barjera), kas saskan ar izvēles moduļa tukšas rindas noteikšanu. `MpscRing` patērētāja puse raksta tikai savā kešatmiņas vārdā un neveic CAS.

### Vienas šūnas nodošana un segmentētās rindas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// DROŠĪBA: šajā piemērā ir tikai viens ražotājs un viens patērētājs.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` un `OneMpmc::new()` neņem ietilpību; to loģiskā ietilpība ir fiksēta 1, bet stāvoklis un šūna ir iekļauti struktūrā.

`SpscSeg::new()`, `MpscSeg::new()` un `MpmcSeg::new()` rada neierobežotas rindas. `push` neatgriež kļūdu, taču ir `unsafe`: izsaukējam jābūt vienīgajam ražotājam. `try_pop` tāpat prasa, lai būtu tikai viens patērētājs. `trim_spare` atbrīvo rezerves baseinā esošos blokus un atgriež to skaitu.

### Modināšana, atkāpšanās un stāvināšana

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sūtītājs: ja mērķis jau ir modināts, atgriež true un nav nepieciešams sistēmas izsaukums; ja modināšana ceļā vēl nav pabeigta, izsaukums tiek sākts pašam
let already_awake = flag.mark_notified();
// Mērķa cikls: publicē IDLE un atgriež, vai pastāv ar to konkurences piedalīta modināšana
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Pilnu, darbojošos versiju skatiet `examples/wake_backoff.rs`.

`AwakeFlag` konstruktors `new` atgriež stāvokli `AWAKE`; `set_awake` notīra gaidošos paziņojumus, bet `reset_to_idle` pirms aiziešanas miegā publicē `IDLE`. `mark_notified` reģistrē modināšanu un norāda, vai šoreiz bija nepieciešams sistēmas izsaukums: ja mērķis ir modrs, atgriež true. Ja ir tikai `NOTIFIED` bits, tas nozīmē, ka cita sūtītāja izsaukums vēl ir ceļā; vispirms tiek veikta ierobežota griešanās un atkāpšanās, lai ļautu tam pabeigties. Ja mērķis pāriet uz `AWAKE`, paziņojums tiek uzskatīts par piegādātu; ja pieteikums tiek atsaukts, tas tiek atkārtots un atgriež false, lai izsaukējs pats sāktu sistēmas izsaukumu.

`BackoffCfg::new(spin_limit, yield_limit)` norāda budžetu; `Backoff::new` izmanto pašreizējo globālo konfigurāciju, `with_cfg` — norādīto konfigurāciju, `with_profile` — no `HardwareProfile` izsecināto griešanas un atkāpšanās dziļumu, bet `for_selector_wait` — izvēles moduļa bloķējošajai gaidīšanai. `spin`, `snooze` un `yield_now` virza secību, `is_done` norāda budžeta izsīkumu, bet `reset` sāk to no jauna. `set_cfg` pārraksta procesa līmeņa konfigurāciju, bet `active_cfg` atgriež pašlaik spēkā esošo konfigurāciju.

`hio_queue::park` moduļa `wait`, `wait_timeout`, `wake_one` un `wake_all` operācijas darbojas ar `AtomicU32`. `Doorbell` nodrošina `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` un `park_until`.

### Sākotnējās rindas saskarne

`RawQueue` definē `Item` un `IS_BOUNDED` un nodrošina šādas metodes:

- `unsafe try_push_ptr`: pārvieto vienu elementu no rādītāja; veiksmes gadījumā īpašumtiesības tiek nodotas rindai.
- `unsafe try_push` un `unsafe try_push_one`: ieliek elementu pēc vērtības; neveiksmes gadījumā atgriež sākotnējo vērtību. Izsaukējam jābūt rindai atļautam ražotājam. `try_push_one` veic tikai vienu pārbaudi: ja cilpa ir pilna, nekavējoties neizdodas un neizpilda bloķējošā sūtītāja pilnas cilpas kompensējošo griešanos; to izmanto asinhronā sūtīšanā un `try_send`, lai izsaukējs pats kontrolētu atkārtotu mēģinājumu budžetu.
- `unsafe try_pop` un `unsafe try_pop_final`: izņem elementu; izsaukējam jābūt rindai atļautam patērētājam. Pēdējo izmanto gaidīšanas un izvēles ceļu atkārtotai pārbaudei.
- `len`, `cap`, `is_empty` un `is_full`: pārbauda garumu un ietilpību; neierobežotai rindai `cap` atgriež `None`.

`RawSelectQueue` pievieno `Token` un `CLAIM_ON_SELECT` un nodrošina:

- `unsafe try_select`: mēģina izvēlēties nākamo lasāmo elementu un atgriež token; ja `CLAIM_ON_SELECT` ir true, vienlaikus rezervē arī šūnu.
- `unsafe read_token`: pēc tokena izņem elementu.
- `unsafe drop_token` — atbrīvo vēl neizlasīto slota tokenu; jāizsauc, ja `CLAIM_ON_SELECT` ir `true`.

`MpmcRing`, `OneMpmc`, `MpmcSeg` un `MpmcShardSeg` īstenojumos `CLAIM_ON_SELECT` ir `true`, bet pārējos — `false`.

`CachePad<T>` izlīdzina vērtību saskaņā ar kešlīnijas robežām; to konstruē ar `CachePad::new`, un publiskie lauki tieši satur iekšējo vērtību.

### Gaidīšana starp procesiem

`OsSharedPark` īsteno `hio_trait::SharedPark` metodes `wait_u32`, `wake_one` un `wake_all`. macOS ar `dlsym` atrisina `os_sync_wait_on_address`, Linux izmanto `FUTEX_WAIT_BITSET` ar monotona pulkstenī beigu termiņu, Miri izmanto procesa iekšējo tabulu; citās sistēmās tiek atgriezts `Unsupported`. Procesa iekšējā tabula sadala ierakstus kausos pēc adreses haša; `wake_one` pamodina visu kausu, un pārējie tajā gaidošie, pārbaudījuši savas vērtības, atkal apstājas. Konfliktējošām adresēm pamodināšana netiek zaudēta.

`ShmParkTable<BUCKET>` ir gaidīšanas skaitītāju tabula koplietotās zonas galvenē, kas satur `magic`, `region_hash` un `wait_cnt_li`; to inicializē ar `init_in_place(region_hash)`. Katra kausa vārdā epohas numerācija tiek glabāta augstākajos 16 bitos, bet pašreizējās epohas gaidīšanas skaits — zemākajos 16 bitos. Windows starpprocesu gaidīšana pēc `epoch & 15` pārmaiņus izmanto 16 nosauktas signālus, tāpēc dažādas adreses vienā kausā nevar savstarpēji nozagt pamodināšanu.

`ShmParkCtx::new(table, base_addr)` piesaista gaidīšanas tabulu un pašreizējā procesa kartējuma bāzes adresi; `rel_offset` pārrēķina atomāro adresi par kartējuma iekšējo nobīdi. Windows šis konteksts glabā atvērtos nosaukto signālu rokturus starpprocesu gaidīšanai, un konteksta destruktora laikā tie tiek vienoti aizvērti ar `CloseHandle`; procesa līmeņa pastāvīgas kešatmiņas vairs nav.

### Koplietotās atmiņas gredzeni un lapu struktūras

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

Pilnu, izpildāmu versiju skatiet `examples/shm_ring.rs`.

`ShmSpscRing` un `ShmMpscRing` koplietotās zonas bāzes adresei jābūt izlīdzinātai vismaz ar 128 baitiem; `ShmRingHdr`, `ShmProducerLine` un `ShmConsumerLine` atrodas nobīdēs 0, 128 un 256. Abu gredzenu elementu tipiem jāīsteno `Copy`; `ShmPagedSlab` pieprasa `ShmPlain` — tipu bez padding, bez rādītājiem, kuram der jebkurš bitu modelis un kurš īsteno `Copy`. Skalāri tipi un masīvi jau ir īstenoti. `usize` un `isize` tiek izmantoti, ja abās pusēs ir vienāds vārda platums; dalot datus starp dažādām arhitektūrām, jāizmanto fiksēta platuma tipi.

Īpaši definētas struktūras ar `#[repr(C)]` var pašām nodrošināt atbilstību, ja laukiem nav padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: lauki ir izvietoti cieši bez padding, un visiem veselo skaitļu bitu modeļiem ir derīga nozīme.
unsafe impl ShmPlain for Row {}
```

Konstruēšana un piesaiste:

- `required_byte_len(cap)` atgriež precīzi nepieciešamo baitu skaitu.
- `init_in_slice` inicializē struktūru rakstāmā šķēlumā.
- `unsafe init_raw` inicializē struktūru pie sākotnējās kartējuma rādītāja.
- `unsafe attach_raw` un `unsafe attach_shm` piesaista struktūru jau inicializētam kartējumam; `attach_shm` pieņem `hio_trait::ShmRegion`.

`ShmSpscRing` nodrošina `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` un `cap`. `ShmMpscRing` nodrošina `try_push`, `try_pop`, `len`, `is_empty` un `cap`.

SPSC gredzens nodala ražotāja un patērētāja stāvokli, tāpēc katram darba procesa PID ieteicams izmantot vienu gredzenu. MPSC gredzenā tiek pieņemts, ka ražotāji savstarpēji uzticas: ja ražotājs sabrūk pēc `tail` pieprasīšanas, bet pirms `slot.turn` publicēšanas, patērētājs apstāsies pie šī nepabeigtā slota.

`ShmPagedSlab<T: ShmPlain>` piešķir slotus fiksētā, iepriekš kartētā zonā un nodrošina `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` un `for_each_live`.

Ja `update` slēgtā funkcija izraisa panic, slots tiek atjaunots ar pirms atjaunināšanas esošo `TAG_LIVE` stāvokli; slodze netiek pārrakstīta un vecais rokturs joprojām ir derīgs. Piešķirtiem slotiem tiek atjaunoti bitu kartējumā nepareizi dzēstie biti, ko izraisījuši nokavēti `free` izsaukumi.

Ja rakstītājs sabrūk `alloc` vai `update` vidū, attiecīgais slots uz visiem laikiem paliks rakstīšanas stāvoklī: `free`, `update` un `try_read_snapshot` pret to neizdosies, un slots vairs netiks piešķirts. Gredzena puses sabrukuma robežas ir aprakstītas moduļa dokumentācijā `src/shm_ring.rs`, bet šis punkts attiecas uz slab pusi.

Slotu stāvokli apzīmē `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` un `TAG_RETIRED`; sasniedzot `SHM_GEN_MAX` paaudžu skaitu, slots tiek uz visiem laikiem pensionēts. `ShmHandle` apvieno lapas numuru, slotu numuru un paaudzi, nodrošinot `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` un `from_u64`.

`ShmError` satur `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` un `SlabFull`. `ShmSlabHdr` ir eksportēta slab galvenes struktūra; slotu struktūras ārpus moduļa netiek eksportētas.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
