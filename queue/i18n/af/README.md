# hio_queue

Die vryloop-toue en die tussen-prosessie gedeelde-geheue-komponent van hio se uitvoertyd. Dit bied begrensde ringe, oordragte met kapasiteit 1, onbegrensde segmentêre toue, asook ringe en bladsy-gebaseerde slabs op gedeelde geheuemappings. Die wekkingskant bied drietoestand-vlags, topologiebewuste terugtrekking, adreswagting binne 'n proses, en futex- en wait-on-address-aangedrewe operasies tussen prosesse.

Die toue self gebruik slegs atomiese operasies; stilstand en wekking word deur platform-sisteemoproepe gehanteer, en op stelsels sonder adreswagting-primitiewe val dit terug op 'n bakkietabel van toestandsvariabels binne die proses. Ringe, enkelgleuf- en segmentêre toue binne 'n proses val almal onder die `RawQueue`-koppelvlak, sodat selekteerders en waglogika nie die spesifieke toudiere hoef te onderskei nie.

## Prestasie-evaluering

${ ./bench.md }

## Kernkenmerke

- Kasry-afskakeling: `CachePad` lyn op volgens die teikenargitektuur se kasry (x86_64, aarch64, arm64ec, powerpc64 is 128 byte); produkent- en verbruikerkoerses is op verskillende ry geplaas om valse deelname te voorkom.
- Begrensde ringe: Die spoelarrays van `SpscRing`, `MpscRing`, `MpmcRing` word volgens logiese kapasiteit gelê uit; ticketnommers skuif onbenutte stertposisies per omloop oor; produsentes lees op die vinnige pad nie die verbruiker-kopies. `SpscRing` en `LazySpscRing` ondersteun bondel-gestoorde en -ontstoorde, `MpscRing` ondersteun bondel-ontstoorde; `LazySpscRing` allokereer geen spoelgeheue vóór die eerste skryf nie.
- Enkelspoel-oordrag: `OneSpsc` gebruik 'n enkelspoel met 'n atomaire statuswoord; `OneMpsc` en `OneMpmc` gebruik 'n dubbelspoel met ticketnommers; logiese kapasiteit is vas op 1, stoor is ingebou, geen hoopgeheue word toegewys nie.
- Segmentêre toue: `SpscSeg`, `MpscSeg` en `MpmcSeg` het geen kapasiteitslimiet nie; boodskappe word per blok georganiseer, gelees blokke gaan na die reserwebekkie, en in 'n stabiele toestand word die toewyser nie herhaaldelik aangeroep nie.

  Elke gleuf binne 'n blok dra `WRITE`, `READ` en `DESTROY`-toestande; die laaste leser herwin die hele blok.

  Produsente gebruik CAS om nommers toe te ken; die produsent wat die laaste beskikbare gleuf in die blok toeken, installeer die opvolgblok voordat die waarde geskryf word, sodat verbruikers wat die opvolgblok soek nie verby reeds herwonne blokke loop nie.

  Verbruikers van `MpscSeg` lees slegs gepubliseerde gleuwe; verbruikers van `MpmcSeg` ken eers 'n nommer toe en wag dan totdat die ooreenstemmende produsent die waarde inskryf.

  Die onbegrensde MPMC beskik ook oor `MpmcShardSeg`, wat per produsentdraad geshard is: elke spoor is 'n onafhanklike segmentêre tou, elk met sy eie volledige herwinningprotokol. Produsente en verbruikers meeding nie meer om dieselfde nommerreeks nie, en verbruikers skandeer slegs die spore wat in die `used`-bitkaart aangedui is.

  Spore word na verwysing geïnstalleer, en elke spoor kas slegs 'n klein aantal reserweblokke; onbenutte spore kry geen boodskapblokke toegewys nie.
- Opwekkingsvlag: `AwakeFlag` handhaaf die `IDLE`, `NOTIFIED`, `AWAKE` driedruk; `mark_notified` keer onmiddellik terug wanneer die teiken wakker is; as 'n ander stuur se opwekking nog onderweg is, wag eers tot die bewaring beslis is; word dit teruggetrek, word dit herbeë en 'n stelselaanroep geïnisieer; `reset_to_idle` gee opwekkings wat met inslaap kompeteer terug om opwekkings te voorkom om verlore te gaan.
- Gevoeide slaaphek: `SleepGate` bring hekstas, kasry-vulling en die `light_barrier` / `heavy_barrier`-paring in een plek bymekaar, gemeen deur selektores, runtime-kern en UI-lusse. State is `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: na bewaring staan dit eers by `PENDING`; net as opwekking suksesvol is, word dit `SIGNALED`; mislukking trek terug na `ARMED`. Dit verseker dat die party wat 'n onderweg-bewaring sien, wag tot dit beslis is, in plaas daarvan om 'n nie-gelewe-oplegting as reeds verwag te behandel. `AwakeFlag` trek die `NOTIFIED`-bit terug op opwekking-mislukking, sodat 'n herproef nie deur sy eie vorige merk geblokkeer word nie.
- Eenmalige oordrag: `oneshot` gebruik 'n enkele `fetch_or` om die waarde te publiseer en te wek; die ontvanger kan dit met 'n enkele leesoperasie oorneem. Asynkrone wakers word inlyns gestoor, en herhaalde polleer kloon hulle nie weer nie. Dit ondersteun asynkrone polleer, nie-blokkerende ontvangs, kansellasie aan die ontvangkant en sluiting op grond van `drop`.
- Uitstalling en parkering: `Backoff` en `BackoffCfg` bevorder op spin- en oopdraai-begrotings; standaardwaardes word volgens argitektuur en beskikbare CPU-aantal gekies; `set_cfg` kan die globale konfigurasie oorskryf. Die `park`-module verskaf binne-proses `wait`, `wait_timeout`, `wake_one`, `wake_all` en `Doorbell` met gepaarde onsimmetriese sperrings.
- Rou stooel-koppelvlak: `RawQueue` uniformiseer instoor, uittrek, lengte- en kapasiteitsnavrae; `RawSelectQueue` gebruik `try_select` om 'n token te kry, `read_token` om elemente te verplaas; MPMC-implementasies beset spoele in die seleksiefase.
- Die uitleg-vingerafdruk van gedeelde-geheue-klasse word plaaslik met FNV-1a bereken; gedeelde ringe en slabs gebruik geen hash-biblioteek nie; `ihash` word slegs vir die Windows-gebreekte signal-wagtafel-buffertoegang gebruik.
- Wagting tussen prosesse: `OsSharedPark` implementeer `SharedPark` uit [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS gebruik `os_sync_wait_on_address`, terwyl Linux `FUTEX_WAIT_BITSET` en 'n monotone klok se eindtyd gebruik. `ShmParkTable` en `ShmParkCtx` plaas die wagtellingtabelle in die gedeelde mapping en bereken verskuiwings volgens die mapping se basisadres.
- Gedeelde-geheue ringe en slabs: `ShmSpscRing` en `ShmMpscRing` stel binnepunte as byte-verskuiwings relatief aan die kartering-basis voor; dit kan aan verskillende virtuele adresse in verskillende prosesse gekoppel word. `ShmPagedSlab` bied snaappunt-lees via vasblaaie, bitkaarte en generasie-seqlocks.

## Eienskapsbeheer

- `default`: Skakel `std` en `shm` albei aan.
- `std`: Skakel ook `hio_trait/std`, `thiserror?/std`, `libc` en (slegs vir Windows-doelwitte) `ihash` aan. Nuwe inlyne sluit adreswagting en belklokke binne 'n proses (`park`, `Doorbell`, `OsSharedPark`), die eenmalige oordrag van `oneshot`, die omskakeling van `ShmError` na `std::io::Error`, en terugtrekkingskonfigurasie wat op die aantal CPU's gebaseer is. Windows se wagtingstabel vir benoemde semafore gebruik `ihash`.
- `shm`: Voer `thiserror` in. Nuwe elemente sluit `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` en `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` in.
- `spin-stats`: Skakel ook `std` aan. Nuwe inlyne sluit draadlokale terugtrekking- en inflight-leestellers in (`spin_stat::Stats`, `take` en `record_*`), sodat metingstools wagting aan drade kan toeskryf; selekteertellers is in `hio_chan::spin_stat` geleë. Verstek af; wanneer aangeskakel, voeg elke terugtrekkingsstap 'n paar ekstra instruksies by.

Wanneer `std` afgeskakel word (`--no-default-features`), word die hele crate met `#![no_std]` + `alloc` gekompileer: ringe binne 'n proses, enkelgleuf-toue, segmentêre toue, `Backoff`, `AwakeFlag` en `ShmParkTable`/`ShmParkCtx` bly beskikbaar; die opofferingsfase van terugtrekking val terug op `core::hint::spin_loop()`, en versperrings gebruik suiwer hardeware-`fence`. `park`, `Doorbell`, `OsSharedPark` en die omskakeling na `std::io::Error` word verwyder. Wanneer `shm` ook afgeskakel word, word gedeelde geheueringe, gedeelde geheueslabs, `ShmError` en die `thiserror`-afhanklikheid verwyder; die afhanklikheidst bevat dan geen `std`, `libc` of `windows-sys` nie.

## Lê-uitleg

Slegs implementasies wat eksterne padverwysings gebruik behou `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); die oorblywende modules is privaat, en alle openbare items word eenvormig vanaf die crate se wortel plat uitgevoer.

- `src/lib.rs`: Modulverklarings, eienskapsbeheer en openbare eksportasies.
- `src/raw.rs`: `RawQueue` en `RawSelectQueue`-treit.
- `src/pad.rs`: Kasry-opliningsverpakker `CachePad`.
- `src/lap.rs`: Begrensde-ring ticketnommer-berekenings en spoelposisie-kaart.
- `src/heap.rs`: Batch die herwinning van die heap onder glibc om te voorkom dat elke vrystelling 'n `malloc_trim` aktiveer.
- `src/shm_util.rs`: Hulpmiddels vir uitlyning, uitlegberekening en grensvalidasie in die gedeelde gebied.
- `src/spsc_ring.rs`: Begrensde SPSC-ring en versuimde toewysing-variant.
- `src/mpsc_ring.rs`: Begrensde MPSC-ring.
- `src/mpmc_ring.rs`: Begrensde MPMC-ring.
- `src/turn_ring.rs`: Die nommerring wat deur `MpscRing` en `MpmcRing` gedeel word; 'n interne tipe wat nie na buite uitgevoer word nie.
- `src/seg_spare.rs`: Die reserweblokkie `SparePool` en blokprotokol `SpareBlock` vir segmentêre toue; interne tipes.
- `src/one.rs`: Kapasiteit-1 SPSC-, MPSC- en MPMC-stoele.
- `src/seg_spsc.rs`: Onbegrensde SPSC-segmentstoel.
- `src/seg_mpsc.rs`: Onbegrensde MPSC-segmentstoel, enkelticket-ketting, globale FIFO oor produsentes.
- `src/seg_shard.rs`: Die spoor-meganisme wat deur MPSC- en MPMC-gesharde toue gedeel word: draadspoor-kashe, traag installasietabelle, mededinging by eerste installasie, herwinning van reserweblokke, bitkaartskeuring en vernietiging (`std`-funksie).
- `src/seg_mpsc_shard.rs`: Die onbegrensde MPSC-variasie wat per produsentdraad geshard is; elke spoor is 'n onafhanklike `MpscSeg`, met FIFO binne dieselfde draad en ongeordende toegang tussen drade (`std`-funksie).
- `src/seg_mpmc.rs`: Onbegrensde MPMC-segmentstoel, enkelticket-ketting, globale FIFO oor produsentes.
- `src/seg_mpmc_shard.rs`: Die onbegrensde MPMC-variasie wat per produsentdraad geshard is; elke spoor is 'n onafhanklike `MpmcSeg`, en verbruikers skandeer alle spore. FIFO binne dieselfde draad, ongeordende toegang tussen drade (`std`-funksie).
- `src/awake.rs`: Driedruk-opwekkingsvlag.
- `src/sleep_gate.rs`: Slaaphek `SleepGate`, met onderweg-bewaringsstatus `PENDING`.
- `src/oneshot.rs`: Eenmalige enkelwaarde-oorhaling `OneshotTx`, `OneshotRx` en `oneshot` (`std`-eigenskap).
- `src/backoff.rs`: Spin- en oopdraai-uitstalling.
- `src/park.rs`: Binne-proses adres-wagte, opwekking en deurklok (`std`-eigenskap).
- `src/barrier.rs`: Geheueversperrings by wekkingsgrense, verdeel in vier groepe.
  - Asimmetriese pare: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Wanneer Linux 'n versnelde `membarrier` registreer, is die hot-pad nul hardwareslyte; Windows gebruik `compiler_fence` saam met 'n cold-pad `FlushProcessWriteBuffers`; `light_barrier_free` verslaan of die plaaslike ligte helfte sonder hardwareslyte kan, sodat die aanroeper tussen die twee protokolle kan kies.
  - Simmetriese SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Probe-hulpies na RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkeerslyte: `park_fence`.
- `src/park_shared.rs`: Oor-proses `SharedPark`-drywer (`std`-eigenskap) en gedeelde wagtafelloos `std`.
- `src/shm_ring.rs`: Gedeelde-geheue SPSC- en MPSC-ring (`shm`-eigenskap).
- `src/shm_slab.rs`: Gedeelde-geheue geblaai slab (`shm`-eigenskap).
- `src/spin_stat.rs`: draadlokale backoff en inflight-leestellers (`spin-stats`-eienskap).
- `src/error.rs`: `ShmError` (`shm`-eigenskap).

## Gebruik en koppelvlakke

Inproses ringe, enkelslot- en segmentwaglyse implementeer almal `hio_queue::RawQueue`. Stoot- en pop-endpuntmetodes is almal `unsafe`: die aanroeper moet verseker dat elke waglys slegs die toegelate aantal producers en verbruikers het, SPSC een producer en een verbruiker, MPSC meerdere producers en een verbruiker, MPMC onbegrensd. `len`, `cap`, `is_empty` en `is_full` is leeskursors wat veilig gedeel kan word. `MultiProducer` en `MultiConsumer` merk waglyse toe om meerdere producers of verbruikers toe te laat; hoëvlak-kanaals beperk endpoint-handelingskopies daarvolgens. `LazySpscRing` implementeer slegs `RawQueue`; die ander begrensde ringe, enkelslot- en segmentwaglyse implementeer ook `RawSelectQueue` sodat die seleker twee-fase data-haling kan uitvoer.

### Begrensde ringe

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Hierdie voorbeeld is die enigste producer en verbruiker.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

'n Volledige uitvoerbare weergawe in `examples/queue_basic.rs` (demonstreer ook enkelslot-oorgawes en segmentwaglyse).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` skep 'n stoel met logiese kapasiteit `cap`.

`SpscRing` en `LazySpscRing` bied `unsafe push_batch` en `unsafe pop_batch` aan; `MpscRing` bied `unsafe pop_batch` aan (die aanroeper moet die enigste verbruiker wees). SPSC se `unsafe pop_batch_mapped` verskuif die verbruiker-kurser selfs wanneer die afbeelding-sluiting panikeer; opgeneemde slots word nie weer gelees nie; die afbeelding-sluiting mag nie dieselfde ring terugroep nie. `LazySpscRing` toekies die slot-array nie vóór die eerste skryf nie; `is_allocated` verslaan hierdie status.

`MpscRing` en `MpmcRing` deel 'n interne tienvolk-ring `TurnRing`, lok slots via tienvolke, publiseer elemente met `Release` slotstempels en 'n asimmetriese slyte (ligte producer-slyte, swaar parkeerkant-slyte), gepaar met die seleker se leë-waglys-ondersoek; `MpscRing` se verbruik-kant skryf slegs sy eie kaswoorde en doen geen CAS nie.

### Enkelspoel-oorhaling en segmentstoele

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Hierdie voorbeeld is die enigste producer en verbruiker.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ontvang nie 'n kapasiteit nie; logiese kapasiteit is vas op 1; status en spoel is ingebou in die struktuur.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` skep onbegrensde waglyse. `push` keer nie 'n mislukking terug nie, maar is `unsafe`; die aanroeper moet die enigste producer wees; `try_pop` vereis ook 'n enigste verbruiker. `trim_spare` vrystel blokke in die voorraadpoel en keer die aantal terug.

### Opwekking, uitstalling en parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Stuurder: gee true terug wanneer die teiken reeds wakker is, geen stelselaanroep nodig nie; as 'n onderwek opwekking nog nie beslis is nie, word die stelselaanroep self geïnisieer
let already_awake = flag.mark_notified();
// Teikenlus: publiseer IDLE, gee terug of daar 'n opwekking is wat daarmee komp
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

'n Volledige uitvoerbare weergawe in `examples/wake_backoff.rs`.

`AwakeFlag` se `new` gee `AWAKE`-status terug; `set_awake` skoon uitstaande kennisgewings; `reset_to_idle` publiseer `IDLE` vóór inslaap. `mark_notified` noteer opwekking en rapporteer of 'n stelselaanroep nodig is: as die teiken wakker is, gee dit werklik terug; slegs die `NOTIFIED`-bit beteken 'n ander stuurder se aanroep is nog onderwek, spin begrens en draai oop tot dit beslis is; as die teiken na `AWAKE` oorgee, word dit as gelewer beskou; as die bewaring teruggetrek word, word dit herbewaak en vals teruggegee, sodat die aanroeper die stelselaanroep kan inisieer.

`BackoffCfg::new(spin_limit, yield_limit)` spesifiseer begrotings; `Backoff::new` gebruik die huidige globale konfigurasie, `with_cfg` gebruik 'n eksplisiete konfigurasie, `with_profile` ontvang `HardwareProfile`-afgeleide spin- en oopdraai-dieptes, `for_selector_wait` is vir selektor-blokkerende wagte. `spin`, `snooze`, `yield_now` bevorder die reeks; `is_done` rapporteer begroting-uitputting; `reset` begin voor. `set_cfg` skryf proseskategorie-konfigurasie oor; `active_cfg` gee die effektiewe konfigurasie terug.

`hio_queue::park`-module se `wait`, `wait_timeout`, `wake_one`, `wake_all` opereer op `AtomicU32`. `Doorbell` bied `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` en `park_until`.

### Rou stooel-koppelvlak

`RawQueue` definieer `Item` en `IS_BOUNDED` en bied die volgende metodes:

- `unsafe try_push_ptr`: Verplaas 'n element vanaf 'n wyser; op sukses oorgaan eienaard aan die stoel.
- `unsafe try_push`, `unsafe try_push_one`: stoot per waarde; by mislukting keer die oorspronklike waarde terug; die aanroeper moet 'n toegelate producer vir die waglys wees. `try_push_one` soek slegs een keer: 'n volle ring faal onmiddellik sonder die blokkerende send-kant se volle-ring draaitoleransie; dit dien asinkron stuur en `try_send` om hul eie herhaal-begroting te beheer.
- `unsafe try_pop`, `unsafe try_pop_final`: pop 'n element; die aanroeper moet 'n toegelate verbruiker vir die waglys wees; die laaste dien vir wag- en selek-pad naskoepings.
- `len`, `cap`, `is_empty`, `is_full`: Vra lengte en kapasiteit na; `cap` vir onbegrensde stoele gee `None` terug.

`RawSelectQueue` voeg `Token` en `CLAIM_ON_SELECT` by en bied:

- `unsafe try_select`: probeer die volgende leesbare element te selekteer en keer 'n token terug; wanneer `CLAIM_ON_SELECT` waar is, word die slot gelyktydig geclaim.
- `unsafe read_token`: Verplaas 'n element per token.
- `unsafe drop_token`: Gooi 'n ongelees besette-spoel token weg; moet aangeroep word wanneer `CLAIM_ON_SELECT` waar is.

`MpmcRing`, `OneMpmc`, `MpmcSeg` en `MpmcShardSeg` se `CLAIM_ON_SELECT` is waar; die ander implementasies is vals.

`CachePad<T>` skakel die waarde volgens kaslyne uit; `CachePad::new` konstrueer; die openbare veld dra die waarde direk.

### Oor-proses wagte

`OsSharedPark` implementeer `hio_trait::SharedPark` se `wait_u32`, `wake_one` en `wake_all`. macOS los `os_sync_wait_on_address` via `dlsym` op; Linux gebruik `FUTEX_WAIT_BITSET` met 'n monotoniklokkentyd; Miri gebruik 'n inproses-tabel; ander stelsels keer `Unsupported` terug. Die inproses-tabel hash per adres in houfies; `wake_one` wak die hele houf; ander wagters in die houf herskoeplaas hul eie waardes en parkeer weer; botsende adresse verloor nie wakkering nie.

`ShmParkTable<BUCKET>` is 'n wag-telt-tabel in die gedeelde-gebied kop, bevat `magic`, `region_hash` en `wait_cnt_li`; `init_in_place(region_hash)` voltooi inisialisering. Elke houf-woord plaas die roterende epook in die hoë 16 bits en die huidige epook se wagtel in die lae 16 bits. Windows se cross-proses wag roteer 16 genoemde semafore per `epoch & 15`; verskillende adresse in dieselfde houf steel nie elkaars wakkering nie.

`ShmParkCtx::new(table, base_addr)` koppel die wag-tabel aan die huidige proses se kaart-basisadres; `rel_offset` skakel 'n atomiese adres om na 'n binne-kaart afstand. Onder Windows hou hierdie konteks die cross-proses wag se oop genoemde semafoor-handelings, wat saam met die konteks-dekonstruksie via `CloseHandle` toegemaak word; daar is geen proses-vlak permanente mas nie.

### Gedeelde-geheue ringe en geblaaide strukture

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

'n Volledige uitvoerbare weergawe in `examples/shm_ring.rs`.

`ShmSpscRing` en `ShmMpscRing` se gedeelde-geheue-basisadresse word minstens op 128 byte uitgelyn; `ShmRingHdr`, `ShmProducerLine` en `ShmConsumerLine` is onderskeidelik by verskuiwing 0, 128 en 256 geleë. Beide ringe se elementtipes vereis `Copy`; `ShmPagedSlab` vereis `ShmPlain`, d.w.s. 'n `Copy`-tipe sonder padding, sonder wyser, waar enige bitpatroon geldig is — skalars en arrays is al geïmplementeer. `usize` en `isize` word volgens dieselfde woordwydte aan beide kante gebruik; by argitektuur-oorsteekende deling moet vasweergewysde tipes gebruik word.

`#[repr(C)]`-aangepaste strukture kan self ontkry as velds geen padding het nie:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Velds is dig saamgepak sonder padding; alle heelgetal-bitpatrone is geldig.
unsafe impl ShmPlain for Row {}
```

Konstruksie en koppel:

- `required_byte_len(cap)` gee die presiese bytelengte terug.
- `init_in_slice` inisieer binne 'n skryfbare skyf.
- `unsafe init_raw` inisieer op 'n rou karteringswyser.
- `unsafe attach_raw` en `unsafe attach_shm` koppel aan 'n reeds geïnisialiseerde kartering; `attach_shm` ontvang `hio_trait::ShmRegion`.

`ShmSpscRing` bied `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` bied `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC-ring skei produksie- en verbruikerstate; dit is geskik vir een ring per werkproses-PID. MPSC-ring aanvaar wedersydse vertroue tussen produsentes: as 'n produisent ná `tail`-bewaring maar vóór `slot.turn`-publikasie crash, sal die verbruiker by daardie onvoltooide spoel stagneer.

`ShmPagedSlab<T: ShmPlain>` allokseer skuif in 'n vaste vooraf-gekaarte area en bied `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` en `for_each_live`.

Wanneer `update` se sluiting panieker, word die skuf herstel na die voor-aans `TAG_LIVE`-toestand; die belading word nie verander nie en die ou handvat bly geldig. Reeds toegewyse skuif herstel die bitkaart-bits wat deur 'n vinnige `free` per ongeluk uitgevee is.

Die skrywer se crash tydens `alloc` of `update` laat die skuf vir ewig in skryfstand: `free`, `update` en `try_read_snapshot` misluk almal vir daardie skuf, en die skuf word nie meer toegewys nie. Die ring-kant se crashgrense staan in `src/shm_ring.rs` se modulodokumentasie; die slab-kant se is hierdie item.

Skuiftoestande word met `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` en `TAG_RETIRED` gemerk; nadat die generasie `SHM_GEN_MAX` bereik, word die skuf vir ewig opgehou. `ShmHandle` pak bladsynommer, skufnommer en generasie in, en bied `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` en `from_u64`.

`ShmError` sluit `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` en `SlabFull` in. `ShmSlabHdr` is die geëksporteerde slab-kopstruktuur; die skufstruktuur word nie buite-toe geëksporteer nie.

## Prestasie-evaluering besonderhede

${ ./bench/detail.md }
