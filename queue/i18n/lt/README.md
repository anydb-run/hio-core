# hio_queue

hio vykdymo metu naudojamas be užrakto eilių ir tarp procesų bendrinamos atminties komponentas. Jis siūlo ribotą žiedą, vieno elemento perdavimą, neribotą segmentuotą eilę, taip pat bendrinamos atminties žiedus ir puslapiais skirstomus slubus. Pradėjimo pusėje teikiami trijų būsenų žymekliai, topologiją atsižvelgiantis delsimas, proceso viduje veikiantis laukimas pagal adresą, taip pat tarp procesų veikiančios futex ir wait-on-address priemonės.

Pačios eilės naudoja tik atomines operacijas; sustabdymas ir pradėjimas vykdomi platformos sisteminiais kvietimais, o sistemose, kuriose nėra adresinio laukimo primityvų, grįžtama prie proceso viduje veikiančių sąlyginių kintamųjų kibirų lentelės. Proceso viduje veikiantys žiedai, vieno elemento ir segmentuotos eilės vienodai pritaikomi per `RawQueue` sąsają, todėl parinkiklio ir laukimo logikai nereikia atskirti konkrečių eilės tipų.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Atminties eilutės izoliavimas: `CachePad` sulygiuota pagal tikslinės architektūros atminties eilutės dydį (x86_64, aarch64, arm64ec ir powerpc64 – 128 baitų), todėl gamintojo ir vartotojo žymekliai patenka į skirtingas eilutes, išvengiama klaidingo bendrinimo.
- Ribotas žiedas: `SpscRing`, `MpscRing` ir `MpmcRing` elementų masyvai išdėstomi pagal loginį talpą, bilietų numeriai praleidžia kiekvieno rato nenaudojamą galinę dalį, o gamintojas greitojoje kelyje neskaito vartotojo žymeklio. `SpscRing` ir `LazySpscRing` palaiko masinį įterpimą bei išėmimą, `MpscRing` – masinį išėmimą; `LazySpscRing` nepaskiria elementų atminties iki pirmojo įrašymo.
- Vieno elemento perdavimas: `OneSpsc` naudoja vieną elementą ir atominius būsenos žodžius, o `OneMpsc` ir `OneMpmc` – du elementus bei bilietų numerius; loginis talpumas fiksuotas ir lygus 1, duomenys laikomi tiesiogiai, be krūvos atminties skyrimo.
- Segmentuota eilė: `SpscSeg`, `MpscSeg` ir `MpmcSeg` talpumas nėra ribojamas, pranešimai organizuojami blokais, perskaityti blokai perduodami į atsarginių blokų baseiną, todėl stabilioje būsenoje skirstytuvas nėra nuolat kviečiamas.

  Kiekvienas elementas bloke turi `WRITE`, `READ` ir `DESTROY` būsenas, o visą bloką atkuria paskutinis jį perskaitęs vartotojas.

  Gamintojas CAS operacija pasiima bilieto numerį; gamintojas, pasiėmęs paskutinę laisvą elemento vietą bloke, prieš įrašydamas vertę prijungia kitą bloką, todėl vartotojas, ieškodamas kito bloko, nepraleis jau atkurtų blokų.

  `MpscSeg` vartotojas skaito tik paskelbtus elementus; `MpmcSeg` vartotojas pirmiausia pasiima bilieto numerį, o tada laukia, kol atitinkamas gamintojas įrašys vertę.

  Neribotam MPMC taip pat skirtas pagal gamintojo gijas suskaidytas `MpmcShardSeg`: kiekviena gija yra atskira segmentuota eilė, turinti visą atkūrimo protokolą, todėl gamintojai ir vartotojai nebesivaržo dėl tos pačios bilietų eilutės, o vartotojai pagal `used` bitų žemėlapį skenuoja tik naudotas gijas.

  Gijos įdiegiamos pagal poreikį, o kiekvienoje jų talpinama tik nedidelė atsarginių blokų dalis; nenaudojamose gijose pranešimų blokai neskiriami.
- Pradėjimo žymeklis: `AwakeFlag` saugo tris būsenas – `IDLE`, `NOTIFIED` ir `AWAKE`; `mark_notified` grąžina rezultatą iš karto, jei tikslas jau budrus, o aptikęs, kad kito pradėjimas dar vyksta, pirmiausia palaukia, kol pasiėmimas baigsis; atšaukus procedūrą žymeklis paimamas iš naujo ir inicijuojamas sisteminis kvietimas. `reset_to_idle` grąžina su užmigimu varžomą pradėjimą, kad nepradėjimas nebūtų prarastas.
- Vieningas miego vartų mechanizmas: `SleepGate` sujungia vartų būseną, atminties eilutės papildymą ir `light_barrier` / `heavy_barrier` poras, kad juos galėtų naudoti parinkiklis, vykdymo metu veikiantis branduolys ir UI ciklas. Būsenos yra `IDLE`, `ARMED`, `PENDING` ir `SIGNALED`: pasiėmus žymeklį pirmiausia sustabdoma būsenoje `PENDING`, sėkmingai pradėjus ji pakeičiama į `SIGNALED`, o nesėkmės atveju grįžtama į `ARMED`. Todėl, pamatęs vykstantį pasiėmimą, kodas palaukia, kol jis baigsis, užuot nesėkmingai neužbaigtą pradėjimą laikęs pranešimu. `AwakeFlag` pradėjimui nepavykus atšaukia `NOTIFIED` bitą, kad kitas bandymas nebūtų užblokuotas ankstesnio žymėjimo.
- Vienkartinis perdavimas: `oneshot` viena `fetch_or` operacija paskelbia vertę ir pradeda gavėją, todėl gavėjas gali ją pasiimti atlikęs vieną skaitymą; asinchroniniai pranešėjai laikomi tiesiogiai, o pakartotinis apklausimas jų neklonuoja iš naujo. Palaikoma asinchroninė apklausa, neblokuojamas priėmimas, gavėjo atšaukimas ir uždarymas pagal drop.
- Delsimas ir sustabdymas: `Backoff` ir `BackoffCfg` pereina dviem lygiais – sukinimusi ir procesoriaus atidavimu – o numatytos vertės parenkamos pagal architektūrą ir prieinamų CPU skaičių; `set_cfg` gali pakeisti bendrąją konfigūraciją. `park` modulis teikia proceso viduje veikiančias funkcijas `wait`, `wait_timeout`, `wake_one` ir `wake_all`, taip pat porines asimetrines barjeras su `Doorbell`.
- Primityviųjų eilių sąsaja: `RawQueue` vienodai teikia įterpimą, išėmimą, ilgio ir talpos užklausas; `RawSelectQueue` per `try_select` gauna žetoną, o per `read_token` perkelia elementus, kai MPMC implementacija elementų vietas rezervuoja pasirinkimo etape.
- Bendrinamos atminties galvutės išdėstymo pirštų atspaudis apskaičiuojamas vietiniu FNV-1a algoritmu, todėl bendrinamiems žiedams ir slubams nenaudojama hash biblioteka; `ihash` naudojamas tik Windows vardinų semoforų laukimo lentelių talpyklai.
- Tarp procesų veikiantis laukimas: `OsSharedPark` įgyvendina [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) `SharedPark` sąsają. macOS naudoja `os_sync_wait_on_address`, o Linux – `FUTEX_WAIT_BITSET` ir monotoniškojo laikrodžio galutinę datą. `ShmParkTable` ir `ShmParkCtx` įdeda laukimų skaičiavimo lentelę į bendrinamą atminties žemėlapį ir pagal žemėlapio bazinį adresą perskaičiuoja poslinkius.
- Bendrinamos atminties žiedai ir slubai: `ShmSpscRing` ir `ShmMpscRing` vidinius rodyklius išreiškia kaip baitų poslinkius nuo žemėlapio bazinio adreso, todėl juos galima prijungti prie skirtingų virtualių adresų skirtinguose procesuose; `ShmPagedSlab` naudoja fiksuotus puslapius, bitų žemėlapį ir kartotinių sekos numerių seqlock, kad galėtų pateikti momentinių nuotraukų skaitymą.

## Savybių valdymas

- `default`: kartu įjungia `std` ir `shm`.
- `std`: kartu įjungia `hio_trait/std`, `thiserror?/std`, `libc` ir (tik Windows tikslams) `ihash`. Pridedamas proceso viduje veikiantis laukimas pagal adresą ir varpeliai (`park`, `Doorbell`, `OsSharedPark`), `oneshot` vienkartinis perdavimas, `ShmError` konvertavimas į `std::io::Error`, taip pat pagal CPU skaičių nustatomas delsimas; Windows vardinų semoforų laukimo lentelėje naudojamas `ihash`.
- `shm`: įtraukiamas `thiserror`. Nauji tipai: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` bei `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: kartu įjungiamas `std`. Nauji gąsliui specifiniai atitolimo ir inflight skaitymo skaitikliai (`spin_stat::Stats`, `take` ir `record_*`), leidžiantys matavimo įrankiams priskirti laukimą konkrečiam gąsliui; selektoriaus skaitikliai yra `hio_chan::spin_stat`. Numatytai išjungta, įjungus kiekviena atitolimo žingsnė prideda kelias instrukcijas.

Išjungus `std` (`--no-default-features`), visas kratinis kompiliuojamas kaip `#![no_std]` + `alloc`: procese esantys žiedai, vieno lizdo eilės, segmentuotos eilės, `Backoff`, `AwakeFlag` bei `ShmParkTable`/`ShmParkCtx` lieka naudotini, atitolimo leismo fazė degraduoja į `core::hint::spin_loop()`, barjerai eina per gryną hardware'ą `fence`; `park`, `Doorbell`, `OsSharedPark` ir `std::io::Error` konversijos pašalinami. Išjungus dar ir `shm`, pašalinami dar bendrinės atminties žiedai, bendrinės atminties slab, `ShmError` ir `thiserror` priklausomybė – tuo metu priklausomybių medyje nebėra `std`, `libc` ir `windows-sys`.

## Failų išdėstymas

Tik tiems modulims, kuriuos išorė cituoja per kelį, išlaikomas `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); kiti moduliai privatumo, vieši elementai vieningai eksportuojami iš kratinio šaknies.

- `src/lib.rs`: modulių deklaracijos, savybių vartai ir viešas eksportas.
- `src/raw.rs`: `RawQueue` ir `RawSelectQueue` savybės.
- `src/pad.rs`: talpos eilutės išlyginimo apvalkalas `CachePad`.
- `src/lap.rs`: riboto žiedo bilietaus skaičiavimai ir lizdo žemėlapis.
- `src/heap.rs`: glibc aplinkoje – kūpinės atminties grąžinimo partijų mažinimas, kad kiekvienas `free` nesukeltų `malloc_trim`.
- `src/shm_util.rs`: bendrinės srities išlyginimas, išdėstymo skaičiavimai ir ribų patikros pagalbos.
- `src/spsc_ring.rs`: ribotas SPSC žiedas ir lėto priskyrimo variacija.
- `src/mpsc_ring.rs`: ribotas MPSC žiedas.
- `src/mpmc_ring.rs`: ribotas MPMC žiedas.
- `src/turn_ring.rs`: `MpscRing` ir `MpmcRing` bendras bilietaus žiedas, vidinis tipas, neeksportuojamas išorėje.
- `src/seg_spare.rs`: segmentuotos eilės rezervinių blokų baseinas `SparePool` ir bloko protokolas `SpareBlock`, vidiniai tipai.
- `src/one.rs`: SPSC, MPSC, MPMC eilės, kurių talpa – 1.
- `src/seg_spsc.rs`: neribota SPSC segmentuota eilė.
- `src/seg_mpsc.rs`: neribota MPSC segmentuota eilė, viena bilietaus grandinė, tarp generatorių globalus FIFO.
- `src/seg_shard.rs`: MPSC ir MPMC šakotos eilės bendras tako mechanizmas: gąslio tako kešas, vėlavimo diegimo lentelė, pirmo diegimo konkurencija, rezervinių blokų grąžinimas, bitų žemėlapio skenavimas ir naikinimas (`std` savybė).
- `src/seg_mpsc_shard.rs`: neriboto MPSC pagal generatorių gąslį šakota variacija, kiekviename takui – nepriklausoma `MpscSeg`, to paties gąslio viduje FIFO, tarp gąslių – be eilės (`std` savybė).
- `src/seg_mpmc.rs`: neribota MPMC segmentuota eilė, viena bilietaus grandinė, tarp generatorių globalus FIFO.
- `src/seg_mpmc_shard.rs`: neriboto MPMC pagal generatorių gąslį šakota variacija, kiekviename takui – nepriklausoma `MpmcSeg`, vartotojas skenuoja visus takus; to paties gąslio viduje FIFO, tarp gąslių – be eilės (`std` savybė).
- `src/awake.rs`: trijų būsėnų pabudinimo ženklas.
- `src/sleep_gate.rs`: miego vartai `SleepGate`, su in-flight pabuvimo būsena `PENDING`.
- `src/oneshot.rs`: vienkartinis vienos reikšmės perdavimas `OneshotTx`, `OneshotRx` ir `oneshot` (`std` savybė).
- `src/backoff.rs`: sukimosi ir leismo atitolimas.
- `src/park.rs`: procese adreso laukimas, pabudinimas ir durvaras (`std` savybė).
- `src/barrier.rs`: pabudinimo ribos atminties barjerai, suskirstyti į keturias grupes.
  - Asimetrinė pora: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux, registruojant ekspedituotą `membarrier`, karštojoje atšakoje – nulis hardware'inių tverinių, Windows – `compiler_fence` ir šaltojoje atšakoje `FlushProcessWriteBuffers`; `light_barrier_free` praneša, ar šios mašinos lengvoji pusė nereikalauja hardware'inio tverinio, kad kviestojas galėtų pasirinkti tarp dviejų protokolų.
  - Simetrinis SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Tyrimo pagalbos po RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Stovinčių tverinys: `park_fence`.
- `src/park_shared.rs`: tarp-proceso `SharedPark` variklis (`std` savybė) ir bendrinis laukimo žemėlapis, kai nėra `std`.
- `src/shm_ring.rs`: bendrinės atminties SPSC ir MPSC žiedai (`shm` savybė).
- `src/shm_slab.rs`: bendrinės atminties puslapinė slab (`shm` savybė).
- `src/spin_stat.rs`: gąsliui specifiniai atitolimo ir inflight skaitymo skaitikliai (`spin-stats` savybė).
- `src/error.rs`: `ShmError` (`shm` savybė).

## Naudojimas ir sąsajos

Vidinio proceso žiedai, vieno lango ir segmentuotos eilutės visos įgyvendina `hio_queue::RawQueue`. Įtraukimo ir ištraukimo galinių taškų metodai yra `unsafe`: kvietimo iniciatorius privalo užtikrinti, kad kiekvienoje eilutėje yra tik leistinas generatorių ir vartotojų skaičius – SPSC: vienas generatorius ir vienas vartotojas, MPSC: keli generatoriai ir vienas vartotojas, MPMC: be apribojimų. `len`, `cap`, `is_empty` ir `is_full` – skaitymo kursoriai, juos saugu bendrinti. `MultiProducer` ir `MultiConsumer` ženklina eilutes, leidžiančias kelis generatorius ar vartotojus; aukštesnio lygio kanalai pagal tai riboja galinių taškų rankenių kopijavimą. `LazySpscRing` įgyvendina tik `RawQueue`; kiti apriboti žiedai, vieno lango eilutės ir segmentuotos eilutės kartu įgyvendina `RawSelectQueue`, skirtą selektoriui dviejų fazių duomenų ėmimui.

### Apribotas žiedas

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Šiame pavyzdyje yra vienintelis generatorius ir vartotojas.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Visą paleidžiamą versiją žr. `examples/queue_basic.rs` (ten taip pat pateikiamos vienos ląstelės perdavimas ir segmentuota eilutė).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` sukuria eilutę, kurios loginis talpos dydis yra `cap`.

`SpscRing` ir `LazySpscRing` siūlo `unsafe push_batch` ir `unsafe pop_batch`, `MpscRing` siūlo `unsafe pop_batch` (kvietimo iniciatorius privalo būti vienintelis vartotojas). SPSC `unsafe pop_batch_mapped` net kai transformacijos uždaruosios funkcijos panikuoja, vis tiek pajuda vartotojo kursorių; išimtos ląstelės nebus perskaitytos; transformacijos uždaruosios funkcijos negali atgalinai kvieči to paties žiedas. `LazySpscRing` iki pirmojo įrašo nepriskiria ląstelių masyvo, `is_allocated` praneša apie šią būseną.

`MpscRing` ir `MpmcRing` bendrina vidinį bilietų žiedą `TurnRing`, pagal bilietus nustato ląstelių pozicijas, elementus paskelbia `Release` ląstelių žingsniais su asimetriškais barjerais (generatorių – šviesus barjeras, blokuojančiosios pusės – sunkus barjeras), suporūsu su selektoriaus tuščios eilutės tyrimu; `MpscRing` vartojimo pusė rašo tik savo kešos žodį, be CAS.

### Vienos ląstelės perdavimas ir segmentuotos eilutės

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Šiame pavyzdyje yra vienintelis generatorius ir vartotojas.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` nepriima talpos, loginė talpa fiksuota – 1, būsena ir ląstelė įterptos struktūroje.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` sukuria neribotą eilutę. `push` negrąžina klaidos, bet yra `unsafe`, kvietimo iniciatorius privalo būti vienintelis generatorius; `try_pop` taip pat reikalauja vieno vartotojo. `trim_spare` atlaisvina atsargos rezervu blokus ir grąžina jų skaičių.

### Pabudimas, atoslūgis ir sustabdymas

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Siuntikas: kai tikslas jau pabudęs, grąžina true, be sistemos šaukimo; jei nebaigtas pabudinimas dar nesulėmė, pats inicijuoja sistemos šaukimą
let already_awake = flag.mark_notified();
// Tikslinis ciklas: paskelbia IDLE, grąžina, ar yra konkuruojantis pabudinimas
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Visą paleidžiamą versiją žr. `examples/wake_backoff.rs`.

`AwakeFlag` `new` grąžina `AWAKE` būseną; `set_awake` išvalo nepanaudotą pranešimą, `reset_to_idle` prieš miegą paskelbia `IDLE`. `mark_notified` įregistruoja pabudinimą ir praneša, ar šį kartą reikia sistemos šaukimo: kai tikslas pabudęs, grąžina true; tik `NOTIFIED` bitas reiškia, kad kito siuntiko šaukimas dar vyksta – pirmiausia riboto atoslūgio sukimas ir perleidimas, laukia jo sulėmimo; jei tikslas pereina į `AWAKE`, laikoma, kad pabudinimas gautas, jei pripažinimas atšauktas, pakartotinai pripažįstama ir grąžinama false – kvietimo iniciatorius inicijuoja sistemos šaukimą.

`BackoffCfg::new(spin_limit, yield_limit)` nurodo biudžetą; `Backoff::new` naudoja dabartinį globalų nustatymą, `with_cfg` – eksplicitinį nustatymą, `with_profile` priima iš `HardwareProfile` išvestą sukimo ir perleidimo gylį, `for_selector_wait` skirta selektoriaus blokavimo laukimui. `spin`, `snooze`, `yield_now` jį tobulina, `is_done` praneša, kad biudžetas išnaudotas, `reset` pradeda iš naujo. `set_cfg` persideda proceso lygio nustatymą, `active_cfg` grąžina galiojantį nustatymą.

`hio_queue::park` modulis – `wait`, `wait_timeout`, `wake_one`, `wake_all` veikia su `AtomicU32`. `Doorbell` siūlo `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ir `park_until`.

### Žemos lygio eilutės sąsaja

`RawQueue` apibrėžia `Item` ir `IS_BOUNDED`, siūlo šiuos metodus:

- `unsafe try_push_ptr`: perkelia elementą iš rodyklo, sėkmės atveju nuosavybė pereina eilutei.
- `unsafe try_push`, `unsafe try_push_one`: įtraukimas per reikšmę, nepaklūto atveju grąžinama pradinė reikšmė; kvietimo iniciatorius privalo būti tos eilutės leistinas generatorius. `try_push_one` tikrina vieną kartą: pilnas žiedas iškart grąžina nepaklūtimą, nevykdo blokavimo siuntimo pilno žiedo toleravimo sukimo – skirta asinchroniniam siuntimui ir `try_send` savarankiškai valdyti pakartojimų biudžetą.
- `unsafe try_pop`, `unsafe try_pop_final`: ištraukia elementą; kvietimo iniciatorius privalo būti tos eilutės leistinas vartotojas, paskutinis skirtas laukimo ir selekcijos kelių tikrinimui.
- `len`, `cap`, `is_empty`, `is_full`: paklausa apie ilgį ir talpą, neribotos eilutės `cap` grąžina `None`.

`RawSelectQueue` prideda `Token` ir `CLAIM_ON_SELECT`, siūlo:

- `unsafe try_select`: bando parinkti sekančią skaitytiną reikšmę ir grąžina tokeną; kai `CLAIM_ON_SELECT` yra true, kartu užima ląstelę.
- `unsafe read_token`: pagal tokeną išima elementą.
- `unsafe drop_token`: meto neskaitytą užimto lizdo token; kai `CLAIM_ON_SELECT` yra true, šis metodas privalo būti iškviestas.

`MpmcRing`, `OneMpmc`, `MpmcSeg` ir `MpmcShardSeg` reikšmė `CLAIM_ON_SELECT` yra true, kitose įgyvendinimuose – false.

`CachePad<T>` lygina vertes pagal kešo eilutę; konstrukcija – `CachePad::new`, viešas laukas tiesiogiai laiko vidinę reikšmę.

### Laukimas tarp procesų

`OsSharedPark` įgyvendina `hio_trait::SharedPark` metodus `wait_u32`, `wake_one` ir `wake_all`. macOS per `dlsym` išverčia `os_sync_wait_on_address`; Linux naudoja `FUTEX_WAIT_BITSET` su monotoniško laikrodžio baigimo laiku; Miri – procesų vidinę lentelę; kitose sistemose grąžinamas `Unsupported`. Procesų vidinė lentelė adresus gruppuoja pagal hash; `wake_one` pabudina visą grupę, kiti tos grupės laukėjantys perpatikrina savo reikšmes ir vėl sustoja; konfliktiniai adresai nepalieka praleistų pabudinimų.

`ShmParkTable<BUCKET>` – laukimo skaitiklio lentelė, esanti bendrosios srities antraštėje, su `magic`, `region_hash` ir `wait_cnt_li`; inicializuoja `init_in_place(region_hash)`. Kiekvieno kredo žodis aukštąsias 16 bitų skiria besisukančiam epoch, žemąsias 16 bitų – dabartinio epoch laukimo skaičiui. Windows tarpprocesinis laukimas pasuka 16 pavadintų signalų pagal `epoch & 15`; to paties kredo skirtingi adresai nesinaudoja vienas kito pabudinimais.

`ShmParkCtx::new(table, base_addr)` sujungia laukimo lentelę su dabartinio proceso atvaizdavimo baziniu adresu; `rel_offset` atominį adresą paverčia atvaizdavimo offsetu. Windows šis kontekstas laiko tarpprocesiniui laukimui atidarytus pavadintų signalų rankinius; konteksto dekonstrukcijos metu visi uždomi per `CloseHandle`, procesų lygio pastovaus kešo nebedaro.

### Bendrosios atminties žiedas ir puslapio struktūra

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

Pilną veikiančią versiją žr. `examples/shm_ring.rs`.

`ShmSpscRing` ir `ShmMpscRing` bendrosios srities bazinis adresas lyginamas bent 128 baitų; `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` atitinkamai offsetuose 0, 128, 256. Abiejų žiedų elementų tipui reikalingas `Copy`; `ShmPagedSlab` reikalauja `ShmPlain`, t. y. be padding, be rodiklių ir su bet kokia bitų forma galiojančio `Copy` tipo – skaliariai ir masyvai įgyvendinti. `usize` ir `isize` naudojami pagal abiejų pusių tą pačią žodžio plotį; dalijant tarp skirtingų architektūrų reikia naudoti fiksuoto pločio tipus.

`#[repr(C)]` sukurtą struktūrą galima pats įgyvendinti, kai laukams nėra padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: laukai glaudžiai išdėstyti be padding, visi skaitmeniniai bitų formos galioja.
unsafe impl ShmPlain for Row {}
```

Konstrukcija ir prijungimas:

- `required_byte_len(cap)` grąžina tikslų baityklų skaičių.
- `init_in_slice` inicializuoja užrašomoje skardinėje.
- `unsafe init_raw` inicializuoja ant žrawo atvaizdavimo rodiklio.
- `unsafe attach_raw` ir `unsafe attach_shm` prijungia prie jau suinicializuoto atvaizdavimo; `attach_shm` priima `hio_trait::ShmRegion`.

`ShmSpscRing` teikia `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` teikia `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC žiedas izoliuoja gamintojo ir vartotojo būsenas, tinkamas, kai kiekvienam darbo proceso PID skirtas vienas žiedas. MPSC žiedas daro prielaidą, kad gamintojai pasitiki vienas kitu: jei gamintojas, prisiėmęs `tail`, bet dar nepublikavęs `slot.turn`, praranda, vartotojas sustos ties tuo nebaigtu lizdu.

`ShmPagedSlab<T: ShmPlain>` lizdus skiria fiksuotoje išankstinio atvaizdavimo srityje; teikia `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ir `for_each_live`.

Jei `update` uždara funkcija panic, lizdas atgauna prieš atnaujinimą buvusią `TAG_LIVE` būseną; krūvis nepakeltas, senas rankinis lieka galiojantis. Priskirtas lizdas suremontuoja vėlavus `free` neteisingai išvalytą bitmapos bitą.

Rašytojas, prarandantis viduje `alloc` ar `update`, priveria lizdą amžinai lipti rašymo būsenoje: `free`, `update` ir `try_read_snapshot` jam visada klysta, lizdas nebeskiriamas. Žiedo pusės prarimo ribos aprašytos `src/shm_ring.rs` modulio dokumentacijoje; slab pusės – šiame punkte.

Lizdo būsena žymima `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; pasiekus `SHM_GEN_MAX` kartą, lizdas amžinai išeina. `ShmHandle` supakuoja puslapio nr., lizdo nr. ir kartą; teikia `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ir `from_u64`.

`ShmError` apima `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ir `SlabFull`. `ShmSlabHdr` – eksportuota slab antraštės struktūra; lizdo struktūra neeksportuojama.

## Įkrovos vertinimo detalės

${ ./bench/detail.md }
