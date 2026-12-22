# hio_queue

Komponenti i radhave pa kyçje dhe i memories së përbashkët ndërmjet procesesh për ekzekutimin e hio. Ai ofron unaza me kufizim, dorëzim me kapacitet 1, radhë të segmentuara pa kufizim, si edhe unaza dhe slab-e të faqezuara mbi hartimin e memories së përbashkët. Ana e zgjimit ofron flamuj me tri gjendje, shmangje të ndjeshme ndaj topologjisë, pritje të adresës brenda procesit, si edhe ngasje futex dhe wait-on-address ndërmjet procesesh.

Vetë radha përdor vetëm operacione atomike; ndalimi dhe zgjimi ecin përmes thirrjeve të sistemit të platformës, ndërsa në sistemet pa primitiva për pritjen e adresës kthehet te tabela e kovave me variabla kushtore brenda procesit. Unazat, slotet e vetme dhe radhat e segmentuara brenda procesit bashkohen te ndërfaqja `RawQueue`, kështu që zgjedhësi dhe logjika e pritjes nuk kanë nevojë të dallojnë llojin konkret të radhës.

## Vlerësimi i performancës

${ ./bench.md }

## Karakteristikat kryesore

- Veçimi i linjave të keshës: `CachePad` rreshtohet sipas madhësisë së linjës së keshës së arkitekturës synuar (x86_64, aarch64, arm64ec, powerpc64 janë 128 bajtë); kursorët e prodhuesit dhe konsumatorit vendosen në linja të ndryshme për të shmangur ndarjen e rreme.
- Unaza me kufizim: tabela e slot-eve të `SpscRing`, `MpscRing` dhe `MpmcRing` organizohet sipas kapacitetit logjik; numrat e biletave anashkalojnë pozicionet e papërdorura në fund të çdo qarku, ndërsa prodhuesi në rrugën e shpejtë nuk e lexon kursorin e konsumatorit. `SpscRing` dhe `LazySpscRing` mbështesin shtyrjen dhe nxjerrjen në grupe, ndërsa `MpscRing` mbështet nxjerrjen në grupe; `LazySpscRing` nuk alokon memorien e slot-eve para shkrimit të parë.
- Dorëzim me një slot: `OneSpsc` përdor një slot dhe një fjalë atomike të gjendjes, ndërsa `OneMpsc` dhe `OneMpmc` përdorin dy slot-e dhe numra biletash; kapaciteti logjik është i fiksuar në 1, ruajtja bëhet në vend dhe nuk alokohet memorie në grumbull.
- Radhë të segmentuara: kapaciteti i `SpscSeg`, `MpscSeg` dhe `MpmcSeg` është pa kufi; mesazhet organizohen në blloqe, ndërsa blloqet e lexuara hyjnë në rezervuarin e blloqeve të rezervuara, duke shmangur thirrjet e përsëritura te alokuesi gjatë gjendjes së qëndrueshme.

  Çdo slot brenda bllokut ka gjendjet `WRITE`, `READ` dhe `DESTROY`; blloku i plotë rikuperohet nga lexuesi i fundit.

  Prodhuesi përdor CAS për të marrë numrin e biletës; prodhuesi që merr slot-in e fundit të disponueshëm brenda bllokut instalon bllokun pasues përpara se të shkruajë vlerën, kështu që konsumatori kur kërkon bllokun pasues nuk kalon mbi blloqe që janë rikuperuar tashmë.

  Konsumatori i `MpscSeg` lexon vetëm slot-et e publikuara; konsumatori i `MpmcSeg` fillimisht merr numrin e biletës dhe pastaj pret që prodhuesi përkatës të shkruajë vlerën.

  MPMC-ja pa kufizim ka gjithashtu `MpmcShardSeg`, të ndarë sipas fijeve të prodhuesit: çdo shirit është një radhë e segmentuar e pavarur, e cila ruan protokollin e plotë të rikuperimit; prodhuesit dhe konsumatorët nuk konkurrojnë më për të njëjtën linjë numrash biletash, ndërsa konsumatorët skanojnë vetëm shiritat e përdorur sipas bitmap-it `used`.

  Shiritat instalohen sipas nevojës dhe secili mban në keshë vetëm një numër të vogël blloqesh rezervë; shiritat e papërdorur nuk alokojnë blloqe mesazhesh.
- Flamujt e zgjimit: `AwakeFlag` mban tri gjendje — `IDLE`, `NOTIFIED` dhe `AWAKE`; `mark_notified` kthehet menjëherë kur synimi është tashmë i zgjuar, ndërsa kur zbulon se zgjimi i dikujt tjetër është ende në rrugë, pret fillimisht që marrja të përfundojë; nëse tërhiqet, e merr përsipër sërish dhe nis thirrjen e sistemit. `reset_to_idle` kthen zgjimin me të cilin konkurron kthimi në gjendje pushimi, duke shmangur humbjen e zgjimeve.
- Porta e unifikuar e gjumit: `SleepGate` bashkon gjendjen e kontrollit të portës, mbushjen e linjave të keshës dhe çiftet `light_barrier` / `heavy_barrier` në një vend, për t'u përdorur nga zgjedhësi, bërthama e ekzekutimit dhe cikli i UI-së. Gjendjet janë `IDLE`, `ARMED`, `PENDING` dhe `SIGNALED`: pas marrjes, gjendja ndalet fillimisht në `PENDING`; vetëm pas zgjimit të suksesshëm vendoset në `SIGNALED`, ndërsa në dështim kthehet në `ARMED`. Kështu, pala që sheh një marrje në rrugë pret që ajo të përfundojë, në vend që ta trajtojë zgjimin e paaftësuar si të njoftuar. Kur zgjimi dështon, `AwakeFlag` tërheq bitin `NOTIFIED`, kështu që përpjekjet e mëvonshme nuk bllokohen nga shenja e mëparshme.
- Dorëzim njëherësh: `oneshot` përdor një `fetch_or` për të publikuar vlerën dhe për të zgjuar; pala marrëse mund ta marrë atë me një lexim të vetëm; zgjuesit asinkronë ruhen në vend dhe nuk klonohen përsëri gjatë kontrollimit të përsëritur; mbështet kontrollin asinkron, marrjen pa bllokim, anulimin nga pala marrëse dhe mbylljen bazuar në `drop`.
- Shmangia dhe ndalimi: `Backoff` dhe `BackoffCfg` përparojnë sipas dy niveleve buxheti — rrotullimit dhe lëshimit të procesorit; vlerat parazgjedhëse zgjidhen sipas arkitekturës dhe numrit të CPU-ve të disponueshme, ndërsa `set_cfg` mund të mbulojë konfigurimin global. Moduli `park` ofron `wait`, `wait_timeout`, `wake_one` dhe `wake_all` brenda procesit, si edhe `Doorbell` me barriera asimetrike të çiftuara.
- Ndërfaqja e radhës së papërpunuar: `RawQueue` unifikon shtyrjen, nxjerrjen, kontrollin e gjatësisë dhe të kapacitetit; `RawSelectQueue` përdor `try_select` për të marrë një token dhe `read_token` për të zhvendosur elementet; implementimi MPMC zë një slot gjatë fazës së zgjedhjes.
- Printi i hartimit të kokës së memories së përbashkët llogaritet lokalisht me FNV-1a; unaza dhe slab-et e përbashkëta nuk përdorin bibliotekë hashimi; `ihash` përdoret vetëm për keshën e tabelës së pritjes së semaforëve me emër në Windows.
- Pritja ndërmjet procesesh: `OsSharedPark` implementon `SharedPark` të [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS përdor `os_sync_wait_on_address`, ndërsa Linux përdor `FUTEX_WAIT_BITSET` dhe afatin kohor të orës monotone. `ShmParkTable` dhe `ShmParkCtx` vendosin tabelën e numërimit të pritjes në hartimin e përbashkët dhe llogarisin zhvendosjet sipas adresës bazë të hartimit.
- Unaza dhe slab-et e memories së përbashkët: `ShmSpscRing` dhe `ShmMpscRing` i shprehin treguesit e brendshëm si zhvendosje bajtash relative ndaj adresës bazë të hartimit, duke mundësuar bashkimin e tyre në adresa virtuale të ndryshme në procese të ndryshme; `ShmPagedSlab` ofron lexime me instantane përmes faqeve fikse, bitmap-it dhe seqlock-ut me breza.

## Kontrolli i veçorive

- `default`: aktivizon njëkohësisht `std` dhe `shm`.
- `std`: aktivizon gjithashtu `hio_trait/std`, `thiserror?/std`, `libc` dhe, vetëm për synimet Windows, `ihash`. Shton pritjen e adresës brenda procesit dhe zilen e portës (`park`, `Doorbell`, `OsSharedPark`), dorëzimin njëherësh `oneshot`, shndërrimin e `ShmError` në `std::io::Error`, si edhe zbulimin e konfigurimit të shmangies sipas numrit të CPU-ve; tabela e pritjes së semaforëve me emër në Windows përdor `ihash`.
- `shm`: Shtyn `thiserror`. Shtohen `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` dhe `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Aktivizon edhe `std`. Shtohen numëruesit e shmangjes lokale sipas thread-it dhe të leximeve në rrjedhë (`spin_stat::Stats`, `take` dhe `record_*`), që mjetet e matjes t'i atribuojnë pritjet thread-it; numëruesit e përzgjedhësit ndodhen në `hio_chan::spin_stat`. Të çaktivizuar si parazgjedhje; pas aktivizimit, çdo hap shmangie shton disa instruksione.

Kur `std` çaktivizohet (`--no-default-features`), i gjithë paketi kompjilohet me `#![no_std]` + `alloc`: unazat brenda procesit, radhët me një slot, radhët e segmentuara, `Backoff`, `AwakeFlag` dhe `ShmParkTable`/`ShmParkCtx` mbeten të përdorshme; faza e heqjes së dorës gjatë shmangies degradohet në `core::hint::spin_loop()`, ndërsa barrierat përdorin vetëm `fence` hardware; `park`, `Doorbell`, `OsSharedPark` dhe shndërrimi me `std::io::Error` hiqen. Nëse çaktivizohet edhe `shm`, hiqen edhe unazat e memories së përbashkët, slab-i i memories së përbashkët, `ShmError` dhe varësia nga `thiserror`; në atë pikë, pemës së varësive nuk i përkasin më `std`, `libc` dhe `windows-sys`.

## Rregullimi i skedarëve

Vetëm implementimet që referohen nga jashtë sipas rrugës ruajnë `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); modulet e tjera janë private, ndërsa elementet e publikuara eksportohen në mënyrë të unifikuar dhe të sheshtë nga rrënja e crate-it.

- `src/lib.rs`: Deklarimet e moduleve, kontrolli i veçorive dhe eksportet e publikuara.
- `src/raw.rs`: Trait-et `RawQueue` dhe `RawSelectQueue`.
- `src/pad.rs`: Paketimi për rreshtim në kahun e keshës, `CachePad`.
- `src/lap.rs`: Llogaritjet e numrave të bileteve dhe hartimi i slot-eve për unazën me kufi.
- `src/heap.rs`: Grupimi i rikthimeve të heap-it nën glibc, për të shmangur që çdo çlirim të nxisë një `malloc_trim`.
- `src/shm_util.rs`: Ndihmësit për rreshtimin, llogaritjen e layout-it dhe verifikimin e kufijve të zonës së përbashkët.
- `src/spsc_ring.rs`: Unaza SPSC me kufi dhe varianti me alokim të vonuar.
- `src/mpsc_ring.rs`: Unaza MPSC me kufi.
- `src/mpmc_ring.rs`: Unaza MPMC me kufi.
- `src/turn_ring.rs`: Unaza e numrave të bileteve e përbashkët për `MpscRing` dhe `MpmcRing`; tip i brendshëm, nuk eksportohet jashtë.
- `src/seg_spare.rs`: Pishina rezervë e blloqeve `SparePool` dhe protokollin e blloqeve `SpareBlock` për radhën e segmentuar; tip i brendshëm.
- `src/one.rs`: Radhë SPSC, MPSC dhe MPMC me kapacitet 1.
- `src/seg_spsc.rs`: Radha SPSC e segmentuar pa kufi.
- `src/seg_mpsc.rs`: Radha MPSC e segmentuar pa kufi, me një zinxhir të vetëm numrash biletesh dhe FIFO globale ndërmjet prodhuesve.
- `src/seg_shard.rs`: Mekanizmi i kanalit i përbashkët për radhët e ndara MPSC dhe MPMC: keshë e kanalit sipas thread-it, tabela e instalimit inert, konkurrencë gjatë instalimit të parë, rikthim i blloqeve rezervë, skanim bitmap dhe shkatërrim (veçoria `std`).
- `src/seg_mpsc_shard.rs`: Varianti i MPSC-së pa kufi i ndarë sipas thread-it të prodhuesit; çdo kanal ka një `MpscSeg` të pavarur, FIFO brenda të njëjtit thread dhe pa rend ndërmjet thread-eve (veçoria `std`).
- `src/seg_mpmc.rs`: Radha MPMC e segmentuar pa kufi, me një zinxhir të vetëm numrash biletesh dhe FIFO globale ndërmjet prodhuesve.
- `src/seg_mpmc_shard.rs`: Varianti i MPMC-së pa kufi i ndarë sipas thread-it të prodhuesit; çdo kanal ka një `MpmcSeg` të pavarur, ndërsa konsumatorët skanojnë të gjitha kanalet; FIFO brenda të njëjtit thread dhe pa rend ndërmjet thread-eve (veçoria `std`).
- `src/awake.rs`: Shenja zgjimi me tri gjendje.
- `src/sleep_gate.rs`: Porta e gjumit `SleepGate`, duke përfshirë gjendjen e pranimit në rrjedhë `PENDING`.
- `src/oneshot.rs`: Dorëzimi njëherësh i një vlere të vetme me `OneshotTx`, `OneshotRx` dhe `oneshot` (veçoria `std`).
- `src/backoff.rs`: Shmangia me spin dhe heqje dore.
- `src/park.rs`: Pritja, zgjimi dhe kambana brenda adresës së procesit (veçoria `std`).
- `src/barrier.rs`: Barrierat e memorisë për kufijtë e zgjimit, të ndara në katër grupe.
  - Çiftimi asimetrik: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Kur Linux regjistron `membarrier` të përshpejtuar, rruga e nxehtë përdor zero barriera hardware; Windows përdor `compiler_fence` plus `FlushProcessWriteBuffers` në rrugën e ftohtë; `light_barrier_free` raporton nëse gjysma e lehtë e makinës nuk kërkon barriera hardware, që thirrësi të zgjedhë anën ndërmjet dy protokolleve.
  - SC simetrik: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Ndihmësit e zbulimit pas RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Barriera parkimi: `park_fence`.
- `src/park_shared.rs`: Driver-i `SharedPark` ndërmjet proceseve (veçoria `std`) dhe tabela e pritjes së përbashkët e disponueshme pa `std`.
- `src/shm_ring.rs`: Unazat SPSC dhe MPSC në memorien e përbashkët (veçoria `shm`).
- `src/shm_slab.rs`: Slab-i i paguajtur në memorien e përbashkët (veçoria `shm`).
- `src/spin_stat.rs`: Numëruesit e shmangjes lokale sipas thread-it dhe të leximeve në rrjedhë (veçoria `spin-stats`).
- `src/error.rs`: `ShmError` (veçoria `shm`).

## Përdorimi dhe ndërfaqet

Rrethet brenda procesit, radët me një slot dhe radët e segmentuara implementojnë të gjitha `hio_queue::RawQueue`. Metodat e skajeve për shtyrje dhe nxjerrje janë `unsafe`: thirrësi duhet të sigurohet që çdo radë të ketë vetëm numrin e lejuar të prodhuesve dhe konsumuesve: SPSC ka një prodhues dhe një konsumues, MPSC ka shumë prodhues dhe një konsumues, ndërsa MPMC pa kufizime. `len`, `cap`, `is_empty` dhe `is_full` janë tregues vetëm-lexues, të cilët mund të ndahen në mënyrë të sigurt. Shenjat `MultiProducer` dhe `MultiConsumer` tregojnë se radët lejojnë shumë prodhues ose konsumues; kanalet e nivelit të lartë i përdorin këto shenja për të kufizuar kopjimin e dorezave të skajeve. `LazySpscRing` implementon vetëm `RawQueue`; rrethet me kufi të tjera, radët me një slot dhe radët e segmentuara implementojnë njëkohësisht edhe `RawSelectQueue`, për përdorim nga përzgjedhësi në dy fazat e marrjes së të dhënave.

### Rrethe me kufi

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SIGURIA: Ky shembull përdor vetëm një prodhues dhe një konsumues.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Versioni i plotë dhe i funksionueshëm gjendet në `examples/queue_basic.rs` (demonstron njëkohësisht dorëzimin me një slot dhe radët e segmentuara).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` dhe `MpmcRing::new(cap)` krijojnë radë me kapacitet logjik `cap`.

`SpscRing` dhe `LazySpscRing` ofrojnë `unsafe push_batch` dhe `unsafe pop_batch`, ndërsa `MpscRing` ofron `unsafe pop_batch` (thirrësi duhet të jetë konsumuesi i vetëm). `unsafe pop_batch_mapped` e SPSC-së e zhvendos treguesin e konsumuesit edhe kur bllokimi i mapimit shkakton panic; slot-et e nxjerra nuk do të lexohen sërish. Bllokimi i mapimit nuk duhet të thërrasë përsëri të njëjtin rreth. `LazySpscRing` nuk alokon tablonë e slot-eve para shkrimit të parë; `is_allocated` raporton këtë gjendje.

`MpscRing` dhe `MpmcRing` përdorin së bashku rrethin e brendshëm të numrave të biletave `TurnRing`, duke lokalizuar slot-et sipas numrit të biletës. Ato përdorin stampën e slot-it `Release` për të publikuar elemente dhe një barrierë asimetrike (barierë e lehtë për prodhuesit, barrierë e rëndë për konsumuesit), e cila bashkëpunon me zbulimin e radëve të zbrazëta nga përzgjedhësi; skaji konsumues i `MpscRing` shkruan vetëm në fjalën e tij të keshes, pa përdorur CAS.

### Dorëzim me një slot dhe radë të segmentuara

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SIGURIA: Ky shembull përdor vetëm një prodhues dhe një konsumues.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` dhe `OneMpmc::new()` nuk pranojnë kapacitet; kapaciteti logjik është i fiksuar në 1, ndërsa gjendja dhe slot-et janë të integruara drejtpërdrejt në strukturë.

`SpscSeg::new()`, `MpscSeg::new()` dhe `MpmcSeg::new()` krijojnë radë pa kufi. `push` nuk kthen dështim, por është `unsafe` dhe thirrësi duhet të jetë prodhuesi i vetëm; `try_pop` kërkon gjithashtu konsumuesin e vetëm. `trim_spare` çliron blloqet nga rezervuari rezervë dhe kthen numrin e tyre.

### Zgjimi, tërheqja dhe ndalimi

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Dërguesi: kur objektivi është tashmë i zgjuar, kthen true pa pasur nevojë për thirrje sisteme; nëse zgjimi në rrugë nuk është konfirmuar ende, nis vetë thirrjen e sistemit
let already_awake = flag.mark_notified();
// Cikli i objektivit: publikon IDLE dhe kthen nëse ka ndonjë zgjim rival
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Versioni i plotë dhe i funksionueshëm gjendet në `examples/wake_backoff.rs`.

`new` e `AwakeFlag` kthen gjendjen `AWAKE`; `set_awake` fshin njoftimet në pritje, ndërsa `reset_to_idle` publikon `IDLE` para se të hyjë në gjumë. `mark_notified` regjistron zgjimin dhe raporton nëse kërkohej thirrje e sistemit: kthen true kur objektivi është i zgjuar; nëse ekziston vetëm biti `NOTIFIED`, kjo do të thotë se thirrja e një dërguesi tjetër është ende në rrugë. Fillimisht bëhet një spin me kufi për t'i lënë kohë të përfundojë; nëse objektivi kalon në `AWAKE`, njoftimi konsiderohet i dorëzuar; nëse marrja e tij tërhiqet, njoftimi merret përsipër sërish dhe kthehet false, ndërsa thirrja e sistemit nis nga thirrësi.

`BackoffCfg::new(spin_limit, yield_limit)` cakton buxhetin; `Backoff::new` përdor konfigurimin aktual global, `with_cfg` përdor një konfigurim të shprehur, `with_profile` merr një `HardwareProfile` për të nxjerrë thellësinë e spin-it dhe të lëshimit, ndërsa `for_selector_wait` përdoret për pritjen bllokuese të përzgjedhësit. `spin`, `snooze` dhe `yield_now` e çojnë përpara sekuencën; `is_done` raporton se buxheti është shteruar, ndërsa `reset` e rifillon atë. `set_cfg` zëvendëson konfigurimin në nivel procesi, ndërsa `active_cfg` kthen konfigurimin aktual.

Metodat `wait`, `wait_timeout`, `wake_one` dhe `wake_all` të modulit `hio_queue::park` operojnë mbi `AtomicU32`. `Doorbell` ofron `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` dhe `park_until`.

### Interfaca e radës bruto

`RawQueue` përkufizon `Item` dhe `IS_BOUNDED`, si dhe ofron metodat e mëposhtme:

- `unsafe try_push_ptr`: zhvendos një element nga një tregues; në rast sukses, pronësia transferohet te radha.
- `unsafe try_push` dhe `unsafe try_push_one`: shtyjnë elementin sipas vlerës; në dështim e kthejnë vlerën origjinale. Thirrësi duhet të jetë prodhuesi i lejuar i kësaj radhe. `try_push_one` kontrollon vetëm një herë: kur rrethi është i mbushur, dështon menjëherë pa ekzekutuar spin-in e tolerancës për dërguesit bllokues, duke u lënë dërgimeve asinkrone dhe `try_send`-it të menaxhojnë vetë buxhetin e ripërpjekjeve.
- `unsafe try_pop` dhe `unsafe try_pop_final`: nxjerrin elementin; thirrësi duhet të jetë konsumuesi i lejuar i kësaj radhe. Versioni i dytë përdoret për rishikim nga rrugët e pritjes dhe të përzgjedhjes.
- `len`, `cap`, `is_empty` dhe `is_full`: kërkojnë gjatësinë dhe kapacitetin; për radët pa kufi, `cap` kthen `None`.

`RawSelectQueue` shton `Token` dhe `CLAIM_ON_SELECT`, si dhe ofron:

- `unsafe try_select`: përpiqet të zgjedhë elementin e radhës së lexueshëm dhe kthen token-in; kur `CLAIM_ON_SELECT` është true, zë gjithashtu slot-in.
- `unsafe read_token`: heq elementin sipas token-it.
- `unsafe drop_token`: heq tokenin e lokacionit që nuk është lexuar ende; duhet thirrur kur `CLAIM_ON_SELECT` është true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` dhe `MpmcShardSeg` kanë `CLAIM_ON_SELECT` true, ndërsa implementimet e tjera e kanë false.

`CachePad<T>` rreshton vlerat sipas vijave të keshës; ndërtohet me `CachePad::new` dhe fushat e publikuara mbartin drejtpërdrejt vlerat e brendshme.

### Prisja ndërmjet proceseve

`OsSharedPark` implementon `wait_u32`, `wake_one` dhe `wake_all` të `hio_trait::SharedPark`. Në macOS, përdoret `dlsym` për të zgjidhur `os_sync_wait_on_address`; Linux përdor `FUTEX_WAIT_BITSET` dhe afatin kohor të orës monotone; Miri përdor një tabelë brenda procesit; sistemet e tjera kthejnë `Unsupported`. Tabela brenda procesit i ndan kutitë sipas hashtit të adresës; `wake_one` zgjon të gjithë kutinë, ndërsa pritësit e tjerë brenda saj kontrollojnë sërish vlerat e tyre dhe ndalen përsëri. Adresat që bien ndesh nuk humbasin zgjimin.

`ShmParkTable<BUCKET>` është tabela e numërimit të pritjeve në kokën e zonës së përbashkët dhe përmban `magic`, `region_hash` dhe `wait_cnt_li`; `init_in_place(region_hash)` përfundon inicializimin. Në fjalën e çdo kutie, epoch-i i rrotullimit zë 16 bitët e sipërm, ndërsa numri i pritjeve në epoch-in aktual zë 16 bitët e poshtëm. Në Windows, pritjet ndërmjet proceseve rrotullohen përmes 16 semaforëve të emërtuar sipas `epoch & 15`; adresa të ndryshme brenda së njëjtës kutie nuk i vjedhin njëra-tjetrës zgjimet.

`ShmParkCtx::new(table, base_addr)` lidh tabelën e pritjeve me adresën bazë të hartimit të procesit aktual; `rel_offset` i shndërron adresat atomike në zhvendosje brenda hartimit. Në Windows, ky kontekst mban dorezat e semaforëve të emërtuar të hapur për pritjet ndërmjet proceseve dhe i mbyll të gjitha me `CloseHandle` gjatë shkatërrimit të kontekstit, pa lënë më keshë të përhershme në nivel procesi.

### Unaza e memories së përbashkët dhe struktura e faqeve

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

Versioni i plotë i ekzekutueshëm gjendet në `examples/shm_ring.rs`.

`ShmSpscRing` dhe `ShmMpscRing` duhet të kenë adresën bazë të zonës së përbashkët të rreshtuar të paktën në 128 bajtë; `ShmRingHdr`, `ShmProducerLine` dhe `ShmConsumerLine` ndodhen përkatësisht në zhvendosjet 0, 128 dhe 256. Llojet e elementeve të të dyja unazave kërkojnë `Copy`; `ShmPagedSlab` kërkon `ShmPlain`, domethënë një lloj `Copy` pa padding, pa tregues dhe me vlefshmëri për çdo model bitësh; skalarët dhe vektorët janë implementuar. `usize` dhe `isize` përdoren me të njëjtën gjerësi fjale në të dyja anët; gjatë shpërndarjes ndërmjet arkitekturave duhet të përdoren lloje me gjerësi të caktuar.

Struktura të personalizuara me `#[repr(C)]` mund të implementojnë vetë llojin kur fushat nuk kanë padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Fushat janë renditur ngushtë pa padding dhe të gjitha modelet bitore të numrave të plotë janë të vlefshme.
unsafe impl ShmPlain for Row {}
```

Ndërtimi dhe bashkëngjitja:

- `required_byte_len(cap)` kthen numrin e saktë të bajteve.
- `init_in_slice` inicializon brenda një feli të shkruajtshëm.
- `unsafe init_raw` inicializon mbi një tregues të papërpunuar të hartimit.
- `unsafe attach_raw` dhe `unsafe attach_shm` bashkëngjiten mbi një hartim të inicializuar; `attach_shm` merr një `hio_trait::ShmRegion`.

`ShmSpscRing` ofron `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` dhe `cap`. `ShmMpscRing` ofron `try_push`, `try_pop`, `len`, `is_empty` dhe `cap`.

Unaza SPSC i ndan gjendjet e prodhuesit dhe të konsumatorit, ndaj është e përshtatshme që çdo proces pune me PID të përdorë një unazë. Unaza MPSC supozon se prodhuesit besojnë mes njëri-tjetrit: nëse një prodhues dështon pasi ka marrë `tail`-in, por para se të publikojë `slot.turn`, konsumatori do të ngecë te kjo vendndodhje e papërfunduar.

`ShmPagedSlab<T: ShmPlain>` alokon vendndodhje brenda një zone të parahartuar me madhësi fikse dhe ofron `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` dhe `for_each_live`.

Nëse mbyllja e `update`-it shkakton panic, vendndodhja rikthehet në gjendjen `TAG_LIVE` të para përditësimit; ngarkesa nuk ndryshon dhe doreza e vjetër mbetet e vlefshme. Vendndodhjet e alokuara i riparojnë bitët e tabelës bitore që janë pastruar gabimisht nga `free`-e të vonuara.

Nëse ana shkruese dështon gjatë `alloc` ose `update`, vendndodhja mbetet përgjithmonë në gjendje shkrimi: `free`, `update` dhe `try_read_snapshot` dështojnë të gjitha ndaj saj dhe ajo vendndodhje nuk alokohet më. Kufijtë e dështimit nga ana e unazës janë dokumentuar në dokumentacionin e modulit `src/shm_ring.rs`; ky pikë i përket anës së slab-it.

Gjendjet e vendndodhjeve shënohen me `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` dhe `TAG_RETIRED`; pasi breza arrijnë `SHM_GEN_MAX`, ato tërhiqen përgjithmonë. `ShmHandle` paketon numrin e faqes, numrin e vendndodhjes dhe brezin, dhe ofron `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` dhe `from_u64`.

`ShmError` përmban `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` dhe `SlabFull`. `ShmSlabHdr` është struktura e eksportuar e kokës së slab-it; struktura e vendndodhjeve nuk eksportohet.

## Hollësitë e vlerësimit të performancës

${ ./bench/detail.md }
