# hio_queue

hio käitusaja lukustamata järjekorda ja protsessidevaheliseks jagatud mälu komponent. See pakub piiratud ringi, mahutavusega 1 üleandmist, piiramatut segmenteeritud järjekorda ning jagatud mälu kaardistusel olevat ringi ja leheküljestatud slabi. Äratamise poolel on kolmeseisundiline lüliti, topoloogiatundlik taganemine, protsessisisene aadressiootus ning protsessidevahelised futex ja wait-on-address draiverid.

Järjekord ise kasutab ainult aatomilisi operatsioone; seisma jäämine ja äratamine toimuvad platvormi süsteemikõnede kaudu ning aadressiootuse primitiive mittetoetavatel süsteemidel taganeb see protsessisiseste sündmusemuutujate korgitabeli juurde. Protsessisisene ring, ühepesaline ja segmenteeritud järjekord langevad kõik ühtselt `RawQueue` liidese alla, mistõttu valija ja ooteloogika ei pea konkreetseid järjekorratüüpe eristama.

## Tootluse hindamine

${ ./bench.md }

## Põhilised omadused

- Vahemälu ridade isoleerimine: `CachePad` joondub sihtarhitektuuri vahemälu rea järgi (x86_64, aarch64, arm64ec ja powerpc64 puhul 128 baiti), nii et tootja ja tarbija kursorid paiknevad eri ridadel ning vältivad valejagamist.
- Piiratud ring: `SpscRing`, `MpscRing` ja `MpmcRing` paigutavad pesade massiivi loogilise mahutavuse järgi; piletinumber jätab igal ringil kasutamata sabapositsioonid vahele ning tootja ei loe kiirteel tarbija kursorit. `SpscRing` ja `LazySpscRing` toetavad partiihaaval lisamist ja eemaldamist, `MpscRing` toetab partiihaaval eemaldamist; `LazySpscRing` ei eralda pesade mälu enne esimest kirjutamist.
- Ühepesaline üleandmine: `OneSpsc` kasutab üht pesa ja aatomilist olekusõna, `OneMpsc` ja `OneMpmc` kasutavad kahte pesa ning piletinumbrit; loogiline mahutavus on fikseeritud väärtusega 1, andmed hoitakse sisemises paigutuses ja heap-mälu ei eraldata.
- Segmenteeritud järjekord: `SpscSeg`, `MpscSeg` ja `MpmcSeg` mahutavus on piiramatu ning sõnumid on korraldatud plokkidena; loetud plokid lähevad varuplokki ning stabiilses olekus ei kutsuta allokaatorit korduvalt.

  Iga ploki sees oleva pesa jaoks on olemas `WRITE`, `READ` ja `DESTROY` olek ning viimane lugeja taastab kogu ploki.

  Tootja hõivab piletinumbri CAS-iga; ploki viimase vaba koha hõivanud tootja paigaldab järgmise ploki enne väärtuse kirjutamist, nii et tarbija ei hüppa järgmist plokki otsides üle juba taastatud plokkide.

  `MpscSeg` tarbija loeb ainult avaldatud pesi; `MpmcSeg` tarbija hõivab esmalt piletinumbri ja ootab seejärel, kuni vastav tootja väärtuse kirjutab.

  Piiramatul MPMC-l on lisaks tootjateriide kaupa jaotatud `MpmcShardSeg`: iga rada on iseseisev segmenteeritud järjekord, mis säilitab kogu taastamisprotokolli; tootjad ja tarbijad ei konkureeri enam sama piletinumbri rea pärast ning tarbija skaneerib `used` bitimaski alusel ainult kasutatud radu.

  Radu paigaldatakse vajaduse korral ning igas reas vahendatakse vaid väike arv varuplokke; kasutamata radadele sõnumiplokke ei eraldata.
- Äratamislüliti: `AwakeFlag` hoiab kolme olekut — `IDLE`, `NOTIFIED` ja `AWAKE`; `mark_notified` tagastab otse, kui sihtmärk on juba ärkvel, ootab teise äratamise käivitumise korral, kuni hõivamine on lõppenud, ning tagasivõtmise korral hõivab uuesti ja käivitab süsteemikõne; `reset_to_idle` tagastab äratamise, millega magamajäämine konkureerib, vältides äratamise kadumist.
- Ühtne magamislülitus: `SleepGate` koondab lülituse oleku, vahemälu rea täitmise ning `light_barrier` / `heavy_barrier` paarid ühte kohta, et neid saaksid kasutada valija, käitusaja tuum ja UI-tsükkel. Olekud on `IDLE`, `ARMED`, `PENDING` ja `SIGNALED`: pärast hõivamist peatutakse esmalt olekus `PENDING`, äratamise õnnestumisel seatakse `SIGNALED` ning ebaõnnestumise korral tagastatakse `ARMED`. Seega ootab hõivamist nägev pool selle lõpuleviimist ega käsitle saatmata äratamist teatamisena. `AwakeFlag` võtab äratamise ebaõnnestumise korral `NOTIFIED` biti tagasi, et järgmine katse ei satuks eelmise märgistuse tõttu ummikusse.
- Ühekordne üleandmine: `oneshot` avaldab väärtuse ja käivitab äratamise ühe `fetch_or` operatsiooniga ning vastuvõtja saab selle ühe lugemisega kätte; asünkroonne waker salvestatakse sisemises paigutuses ja korduv küsitlemine ei kloonita seda uuesti. See toetab asünkroonset küsitlemist, blokeerimata vastuvõttu, vastuvõtja tühistamist ning drop-põhist sulgemist.
- Taganemine ja seisma jäämine: `Backoff` ja `BackoffCfg` edenevad pöörlemise ja protsessi ajastuse loovutamise kahe eelarveastmega; vaikeväärtused valitakse arhitektuuri ja saadaolevate CPU-de arvu põhjal ning `set_cfg` võib üle kirjutada globaalse konfiguratsiooni. `park` moodul pakub protsessisiseseid `wait`, `wait_timeout`, `wake_one` ja `wake_all` ning paaritatud asümmeetrilise barjääriga `Doorbell`.
- Algne järjekorraliides: `RawQueue` ühtlustab lisamise, eemaldamise, pikkuse ja mahutavuse päringud; `RawSelectQueue` kasutab `try_select`-i tokeni saamiseks ja `read_token`-i elementide liigutamiseks, MPMC-juurutus hõivab valikuetapis pesa.
- Jagatud mälu pealkirja paigutuse sõrmejälje arvutab kohalik FNV-1a; jagatud ring ja slab ei kasuta hash-raamatukogu; `ihash` kasutatakse ainult Windowsi nimetatud sünkroneerimisseadmete ootustabeli vahemälus.
- Protsessidevaheline ootus: `OsSharedPark` rakendab [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) `SharedPark`-i; macOS kasutab `os_sync_wait_on_address`-i, Linux aga `FUTEX_WAIT_BITSET`-i ja monotoonse kella tähtaega. `ShmParkTable` ja `ShmParkCtx` paigutavad ootusarvutabeli jagatud kaardistusse ning teisendavad nihe kaardistuse baasadressi järgi.
- Jagatud mälu ring ja slab: `ShmSpscRing` ja `ShmMpscRing` väljendavad sisemisi viitajaid kaardistuse baasadressi suhteliste baitnihetena, mistõttu neid saab lisada eri protsesside erinevatele virtuaaladressidele; `ShmPagedSlab` pakub püsivahemängude, bitimaski ja põlvkondliku seqlocki abil hetktõmmise lugemist.

## Omaduste lülitus

- `default`: lülitab korraga sisse `std` ja `shm`.
- `std`: lülitab lisaks sisse `hio_trait/std`, `thiserror?/std`, `libc` ning (ainult Windowsi sihtmärkide puhul) `ihash`. Lisanduvad protsessisisene aadressiootus ja uksekell (`park`, `Doorbell`, `OsSharedPark`), `oneshot` ühekordne üleandmine, `ShmError` teisendamine `std::io::Error`-iks ning CPU-de arvu põhjal tuvastatav taganemiskonfiguratsioon; Windowsi nimetatud sünkroneerimisseadmete ootustabel kasutab `ihash`-i.
- `shm`: sisse toodud `thiserror`. Uued tüüpide `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ning konstandid `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: koos lubatud `std`. Uued lõigilokaalsed tagasilaske- ja käiguslugemislugejad (`spin_stat::Stats`, `take` ja `record_*`), et mõõtmisvahendid saaksid ootuse konkreetsele lõigule omistada; selektori lugejad asuvad `hio_chan::spin_stat`. Vaikimisi välja lülitatud; lubamisel lisandub iga sammu tagasilaske käigus mõni lisakäsu.

`std` suletud olukorras (`--no-default-features`) kogu krate koostatakse `#![no_std]` + `alloc` abil: protsessisisese ringi, ühe sissuude järjekorra, segmentse järjekorra, `Backoff`, `AwakeFlag` ja `ShmParkTable`/`ShmParkCtx` saab endiselt kasutada; tagasilaske loovutamise etapp taandub `core::hint::spin_loop()`-iks, barjäärid kasutavad puhtat riistvaralist `fence`-i; `park`, `Doorbell`, `OsSharedPark` ja `std::io::Error` teisendus on eemaldatud. `shm` suletud olukorras eemaldatakse lisaks jagatud mälu ringid, jagatud mälu slab, `ShmError` ja `thiserror` sõltuvus; sel juhul sõltuvuspuu ei sisalda `std`-i, `libc`-d ega `windows-sys`-i.

## Failide paigutus

Ainult väljapoole teel viidatud rakendused hoiavad `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); ülejäänud moodulid on privaatset, avalikud elemendid eksportitakse lamedalt krate juurest.

- `src/lib.rs`: moodulide deklaratsioonid, tunnuste lukud ja avalikud eksportid.
- `src/raw.rs`: `RawQueue` ja `RawSelectQueue` traadid.
- `src/pad.rs`: puhverriida joondamise ümbrik `CachePad`.
- `src/lap.rs`: määratud ringi pileti numberi arvutus ja sissuude kaardistamine.
- `src/heap.rs`: kobaru vabastamise partii käsitlemine glibc all, et vältida iga vabastuse korral `malloc_trim` käivitamist.
- `src/shm_util.rs`: jagatud ala joondamise, paigutuse arvutamise ja piiri kontrollimise abivahendid.
- `src/spsc_ring.rs`: määratud SPSC ring ja laiskalustuse variant.
- `src/mpsc_ring.rs`: määratud MPSC ring.
- `src/mpmc_ring.rs`: määratud MPMC ring.
- `src/turn_ring.rs`: `MpscRing` ja `MpmcRing` jagatud pileti ring, sisemine tüüp, väljapoole mitte eksportitud.
- `src/seg_spare.rs`: segmentse järjekorra varu-jaotiste pool `SparePool` ja jaotiste protokoll `SpareBlock`, sisemine tüüp.
- `src/one.rs`: mahuga 1 SPSC, MPSC ja MPMC järjekorrad.
- `src/seg_spsc.rs`: määramatu SPSC segmentne järjekord.
- `src/seg_mpsc.rs`: määramatu MPSC segmentne järjekord, üksik pileti keti, tootjate ülene globaalne FIFO.
- `src/seg_shard.rs`: MPSC ja MPMC eraldatud järjekordade jagatud raiamehhanism: lõigi liinipuhver, laiskade paigalduslaud, esimese paigalduse konkurents, varu-jaotiste taastamine, bitimaatriksi skaneerimine ja hävitamine (`std` tunnus).
- `src/seg_mpsc_shard.rs`: määramatu MPSC tootjalõike kaupa eraldatud variant, igal liinil on iseseisev `MpscSeg`, sama lõigi sees FIFO, lõikide üle ilma järjekorra (`std` tunnus).
- `src/seg_mpmc.rs`: määramatu MPMC segmentne järjekord, üksik pileti keti, tootjate ülene globaalne FIFO.
- `src/seg_mpmc_shard.rs`: määramatu MPMC tootjalõike kaupa eraldatud variant, igal liinil on iseseisev `MpmcSeg`, tarbijas skaneerib kõiki liine; sama lõigi sees FIFO, lõikide üle ilma järjekorra (`std` tunnus).
- `src/awake.rs`: kolmeseisundiline äratajanupp.
- `src/sleep_gate.rs`: magamisluuk `SleepGate`, käigus kinnitatud olekuga `PENDING`.
- `src/oneshot.rs`: ühekordne ühe väärtuse üleandmine `OneshotTx`, `OneshotRx` ja `oneshot` (`std` tunnus).
- `src/backoff.rs`: spinni ja loovutuse tagasilaske.
- `src/park.rs`: protsessisisese aadressi parkimine, ärataja ja uksekell (`std` tunnus).
- `src/barrier.rs`: ärataja piiri mälubaarjäärid, neli rühma.
  - Asümmeetriline paari: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux registreerib kiirendatud `membarrier`-i, nii et kuuma teel on null riistvaralist aed; Windows kasutab `compiler_fence`-i pluss külm tee `FlushProcessWriteBuffers`-i; `light_barrier_free` teavitab, kas kohaliku kerge poole riistvaraline aed on üleliigne, et kõneleja saaks kahe protokolli vahel valida.
  - Sümmeetrine SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW järgse kontrolli abivahendid: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkimise aed: `park_fence`.
- `src/park_shared.rs`: protsessidevaheline `SharedPark` draiver (`std` tunnus) ja ilma `std`-ita kasutatav jagatud ootamistabel.
- `src/shm_ring.rs`: jagatud mälu SPSC ja MPSC ringid (`shm` tunnus).
- `src/shm_slab.rs`: jagatud mälu lehekülline slab (`shm` tunnus).
- `src/spin_stat.rs`: lõigilokaalsed tagasilaske- ja käiguslugemislugejad (`spin-stats` tunnus).
- `src/error.rs`: `ShmError` (`shm` tunnus).

## Kasutamine ja liides

Protsessi siseste rõngaste, üheribaköögi- ja segmenteeritud järjekordade seas rakendavad kõik `hio_queue::RawQueue`. Sisestamise ja eemaldamise otspunkti meetodid on `unsafe`: kutsuja peab tagama, et igas järjekorras oleks ainult lubatud tootjate ja tarbijate arv — SPSC puhul üks tootja ja üks tarbija, MPSC puhul mitu tootjat ja üks tarbija, MPMC puhul suvaline arv. `len`, `cap`, `is_empty` ja `is_full` on ainult lugemisega kursorid, mida saab ohutult jagada. `MultiProducer` ja `MultiConsumer` märgistavad järjekordi, mis lubavad mitut tootjat või tarbijat; kõrgemataseme kanalid piiravad selle alusel otspunkti käepidmete kloonimist. `LazySpscRing` rakendab ainult `RawQueue`; ülejäänud piiratud rõngad, üheribaköögi- ja segmenteeritud järjekorrad rakendavad lisaks ka `RawSelectQueue`, et validaaja saaks andmed kahes etapis hankida.

### Piiratud rõngad

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// OHUTUS: selles näites on ainult üks tootja ja üks tarbija.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Täieliku töötava versiooni leiate failist `examples/queue_basic.rs` (seal demonstreeritakse ka üheribaköögi ja segmenteeritud järjekorda).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` ja `MpmcRing::new(cap)` loovad loogilise mahutavusega `cap` järjekorrad.

`SpscRing` ja `LazySpscRing` pakuvad `unsafe push_batch` ja `unsafe pop_batch`, `MpscRing` pakub `unsafe pop_batch` (kutsuja peab olema ainus tarbija). SPSC `unsafe pop_batch_mapped` viib tarbija kursorit edasi ka siis, kui kaardistuskinnistus tekitab panic’i; juba eemaldatud ribasid ei loeta uuesti. Kaardistuskinnistus ei tohi sama rõngast uuesti kutsuda. `LazySpscRing` ei eralda ribade massiivi enne esimest kirjutamist; `is_allocated` teatab sellest olekust.

`MpscRing` ja `MpmcRing` kasutavad ühist sisemist piletrõngast `TurnRing`, mis lokaliseerib ribasid piletinumbrite järgi. Elementide avaldamiseks kasutatakse `Release`-ribamärke koos asümmeetriliste barjääridega (tootjale kerge barjäär, seisakupoolele raskem barjäär), mis on ühendatud validaaja tühja järjekorra tuvastamisega. `MpscRing` tarbijapool kirjutab ainult oma vahemälu sõna ega kasuta CAS-i.

### Üheribaköögid ja segmenteeritud järjekorrad

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// OHUTUS: selles näites on ainult üks tootja ja üks tarbija.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` ja `OneMpmc::new()` ei võta mahutavust; nende loogiline mahutavus on fikseeritud väärtusele 1 ning olek ja riba on struktuuris sisemine.

`SpscSeg::new()`, `MpscSeg::new()` ja `MpmcSeg::new()` loovad piiramata järjekorrad. `push` ei tagasta viga, kuid on `unsafe`, mistõttu kutsuja peab olema ainus tootja; `try_pop` eeldab samuti ainsat tarbijat. `trim_spare` vabastab varupuldi plokid ja tagastab nende arvu.

### Äratamine, taganemine ja seisma jäämine

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Saatja: kui sihtmärk on juba ärkvel, tagastab true ja süsteemikõnet pole vaja; kui teel olev äratamine pole veel kinnistunud, algatab saatja ise süsteemikõne.
let already_awake = flag.mark_notified();
// Sihtmärgi tsükkel: avaldab IDLE ja tagastab, kas leidub konkureerivat äratamist.
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Täieliku töötava versiooni leiate failist `examples/wake_backoff.rs`.

`AwakeFlag` konstruktor `new` tagastab oleku `AWAKE`; `set_awake` kustutab töötlemata teated, `reset_to_idle` avaldab enne magamaminekut `IDLE`. `mark_notified` registreerib äratamise ja teatab, kas seekord on vaja süsteemikõnet: kui sihtmärk on ärkvel, tagastab true. Kui on seatud ainult `NOTIFIED` bit, tähendab see, et teise saatja kõne on endiselt teel; esmalt tehakse piiratud spin-tsükkel, et anda ootamise õigus ja oodata selle kinnistumist. Kui sihtmärk muutub olekuks `AWAKE`, loetakse teade kohale toimetatuks; kui nõudlus tagastatakse, võetakse see uuesti vastu ja tagastatakse false, mistõttu kutsuja peab süsteemikõne uuesti algatama.

`BackoffCfg::new(spin_limit, yield_limit)` määrab eelarve; `Backoff::new` kasutab praegust globaalset konfiguratsiooni, `with_cfg` kasutab selgesõnalist konfiguratsiooni, `with_profile` võtab vastu `HardwareProfile` põhjal tuletatud spin-tsüklite ja loovutamise sügavuse ning `for_selector_wait` on mõeldud validaaja blokeeritud ootuseks. `spin`, `snooze` ja `yield_now` viivad seeriat edasi, `is_done` teatab eelarve ammendumisest ja `reset` alustab uuesti. `set_cfg` üle kirjutab protsessitasemel konfiguratsiooni, `active_cfg` tagastab kehtiva konfiguratsiooni.

`hio_queue::park` mooduli funktsioonid `wait`, `wait_timeout`, `wake_one` ja `wake_all` opereerivad `AtomicU32`-ga. `Doorbell` pakub `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ja `park_until`.

### Algtaseme järjekorra liides

`RawQueue` defineerib `Item` ja `IS_BOUNDED` ning pakub järgmisi meetodeid:

- `unsafe try_push_ptr`: teisaldab märgistatud elemendi viitajast järjekorda; õnnestumise korral läheb omandiõigus järjekorrale.
- `unsafe try_push` ja `unsafe try_push_one`: sisestavad elemendi väärtuse järgi; ebaõnnestumise korral tagastavad algse väärtuse. Kutsuja peab olema sellele järjekorrale lubatud tootja. `try_push_one` kontrollib ainult üks kord: täis rõnga korral ebaõnnestub kohe ega käivita blokeeritud saatja täisrõnga leevenduslikku spin-tsüklit. Seda kasutavad asünkroonne saatmine ja `try_send`, mis juhtivad ise korduskatsete eelarvet.
- `unsafe try_pop` ja `unsafe try_pop_final`: eemaldavad elemendi. Kutsuja peab olema sellele järjekorrale lubatud tarbija; viimane on mõeldud ootus- ja valikuteede täiendavaks kontrolliks.
- `len`, `cap`, `is_empty` ja `is_full`: päringud pikkuse ja mahutavuse kohta. Piiramata järjekorral tagastab `cap` väärtuse `None`.

`RawSelectQueue` lisab `Token` ja `CLAIM_ON_SELECT` ning pakub:

- `unsafe try_select`: proovib valida järgmise loetava elemendi ja tagastab tokeni; kui `CLAIM_ON_SELECT` on true, hõivab see samal ajal ka riba.
- `unsafe read_token`: eemaldab elemendi tokeni järgi.
- `unsafe drop_token`：visatakse välja lugemata sloti hõivavad tokenid；`CLAIM_ON_SELECT` väärtusega true korral tuleb seda kutsuda。

`MpmcRing`is, `OneMpmc`us, `MpmcSeg`is ja `MpmcShardSeg`is on `CLAIM_ON_SELECT` väärtus true, ülejäänud implementatsioonides on see false.

`CachePad<T>` joondab väärtuse puhvrireadeni, konstrueeritakse `CachePad::new` abil; avalik väli kannab sisemist väärtust otse.

### Protsessidevahelised ootamised

`OsSharedPark` realiseerib `hio_trait::SharedPark` meetodid `wait_u32`, `wake_one` ja `wake_all`. macOS-il lahendatakse `os_sync_wait_on_address` läbi `dlsym`, Linux kasutab `FUTEX_WAIT_BITSET`-i koos monotoonse kella lõppajaga, Miri kasutab protsessisisest tabelit; teised süsteemed tagastavad `Unsupported`. Protsessiseline tabel jagab aadresside järgi rühmitusega, `wake_one` ärkab kogu rühma; teised ootajad rühmas kontrollivad oma väärtusi üle ja parkivad uuesti, konfliktseid aadresse ei kao ärkamine.

`ShmParkTable<BUCKET>` on jagatud piirkonna pealkirjas olev ootamiste loendurite tabel, mis sisaldab `magic`, `region_hash` ja `wait_cnt_li`; `init_in_place(region_hash)` teeb inicialiseerimise valmis. Iga rühma sõna paneb keerleva epochi kõrgematesse 16 vitsi ja jooksva epochi ootamiste loendi madalamatesse 16 vitsi. Windowsi protsessidevaheline ootamine keerdab 16 nimetud semafori vastavalt `epoch & 15`; samas rühmas erinevad aadressid ei varga üksteiselt ärkamist.

`ShmParkCtx::new(table, base_addr)` seob ootamiste tabeli ja praeguse protsessi kaardistuse baas-aadressi; `rel_offset` teisendab atomika aadressi kaardistuse siseseks nihkeks. Windows-il hoiab see kontekst protsessidevahelise ootamise jaoks avatud nimetud semafori käitlusi; konteksti destrueerimisel viivitatakse ühtlase `CloseHandle`-iga ja protsessitasandi püsiv vahemälu ei ole enam olemas.

### Jagatud mälurengid ja leheküljelised struktuurid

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

Täielik käivitatav versioon: vaata `examples/shm_ring.rs`.

`ShmSpscRing`i ja `ShmMpscRing`i jagatud piirkonna baas-aadress on vähemalt 128 baiti kaardiga joondatud; `ShmRingHdr`, `ShmProducerLine` ja `ShmConsumerLine` asuvad nihkudel 0, 128 ja 256. Mõlema renga elemendi tüüp nõuab `Copy`-t; `ShmPagedSlab` nõuab `ShmPlain`-i, s.t. `Copy` tüüpi, millel puuduvad padding ja näitajad ning kõik bitimustrid on kehtivad – skalaarid ja massiivid on realiseeritud. `usize` ja `isize` kasutatakse mõlema poole sama sõna laiusega; arhitektuuridevahelisel jagamisel tuleb kasutada fikseeritud laiusega tüüpe.

`#[repr(C)]` kohandatud struktuur võib ise realiseerida, kui väljal puudub padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Väljad on tihedalt paigutatud ilma paddinguta, kõik arvuliste väärtuste bitimustrid on kehtivad.
unsafe impl ShmPlain for Row {}
```

Konstrueerimine ja liitestamine:

- `required_byte_len(cap)` tagastab täpse baite arvu.
- `init_in_slice` inicialiseerib kirjutatavas viilatus.
- `unsafe init_raw` inicialiseerib algkaardistuse näitajal.
- `unsafe attach_raw` ja `unsafe attach_shm` liidavad inicialiseeritud kaardistusele; `attach_shm` võtab vastu `hio_trait::ShmRegion`.

`ShmSpscRing` pakub `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` ja `cap`. `ShmMpscRing` pakub `try_push`, `try_pop`, `len`, `is_empty` ja `cap`.

SPSC reng eraldab tootja ja tarbija olekut ning sobib ühe renga kohta igat tööprotsessi PID puhul. MPSC reng eeldab tootjate omavahelist usaldust: kui tootja kukub `tail`i nõudmise järel, kuid `slot.turn` avalikustamise enne, jääb tarbija selle lõpetamata sloti juurde seisama.

`ShmPagedSlab<T: ShmPlain>` jaotab slotid fikseeritud eelkaardistatud piirkonnas ning pakub `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ja `for_each_live`.

Kui `update` sulgemine paniku läbib, taastub slot uuendamise eelne `TAG_LIVE` olekusse, koormust ei ole muudetud ja vana käsitlus jääb kehtivaks. Jaotatud slot parandab hilinenud `free` poolt ekslikult kustutatud bitmaapi biite.

Kirjutaja kukkumine `alloc`i või `update`i käigus jätab sloti püsivalt kirjutamisolekusse: `free`, `update` ja `try_read_snapshot` kõik ebaõnnestuvad sellele ning sloti ei jaota enam. Renga poolt kukkumise piirid on dokumenditud `src/shm_ring.rs` moodulidokumendis; slabi poolt on see sissekanne.

Sloti olek on märgitud `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` ja `TAG_RETIRED` märkidega; põlvkond jõudes `SHM_GEN_MAX`-i, on püsivalt pensionile jäetud. `ShmHandle` pakib lehenumbri, sloti numbri ja põlvkonna ning pakub `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ja `from_u64`.

`ShmError` sisaldab `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ja `SlabFull`. `ShmSlabHdr` on eksporditud slab pealkirja struktuur; sloti struktuuri ei ekspordita väljapoole.

## Täiuse hindamise üksikasjad

${ ./bench/detail.md }
