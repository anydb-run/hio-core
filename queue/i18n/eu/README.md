# hio_queue

hio runtime-eko blokeorik gabeko ilarak eta prozesuen arteko memoria partekatuko osagaiak. Begizta mugatuak, kapazitatea 1 duen entrega, ilara segmentatu mugagabeak, eta memoria partekatuko mapatzearen gaineko begizta eta orri-slabak eskaintzen ditu. Esnatze-aldeak hiru-egoerako banderak, topologia-oharko atzerapena, prozesu-barneko helbide-itxaropena, baita prozesuen arteko futexak eta wait-on-address gidatzaileak ere.

Ilarak beren buruak operazio atomikoak baino ez ditu erabiltzen; gelditzea eta esnatzea plataformako sistema-deietatik pasatzen dira, eta helbide-itxaropenaren primitiborik ez duten sistemetan prozesu-barneko baldintza-aldaketen ontzi-taulara itzultzen da. Prozesu-barneko begiztak, ildo bakarreko ilarak eta ilara segmentatuak `RawQueue` interfazera bideratzen dira batera; hautatzaileek eta itxarpen-lodikak ez dute ilara-mota zehatza bereizi behar.

## Prestazio-ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Cache-lerro bereizketa: `CachePad` helburu arkitektura baten cache-lerrotara lerratzen da (x86_64, aarch64, arm64ec, powerpc64 kasuan 128 byte), ekoizlearen eta kontsumidorearen kursorrak lerro desberdinetan daude, benekotze partekatua saihesteko.
- Eraztun mugatuak: `SpscRing`, `MpscRing`, `MpmcRing` tarte-erroak logika kapasitatearen arabera kokatuta daude, zenbakia birka bakoitzean erabiltzen ez diren bukaera posizioak saltatzen ditu, ekoizleak bide bizkorrean ez du kontsumidorearen kursorra irakurten. `SpscRing` eta `LazySpscRing` baten-erremata sartze eta ateratzea onartzen dute, `MpscRing` baten-erremata ateratzea onartzen du; `LazySpscRing` lehen idazketan tarte memoria ez du banatzen.
- Tarte bakarreko elkarguna: `OneSpsc` tarte bakarra eta egoera-erro atomikoa erabiltzen ditu, `OneMpsc`, `OneMpmc` tarte bikoitza eta zenbakia erabiltzen dute; logika kapasitatea 1 finkoa da, biltegiratze inlines da, ez du stack memoria banatzen.
- Ilara segmentatua: `SpscSeg`, `MpscSeg` eta `MpmcSeg`-ek ez dute kapazitate-mugarik; mezuak blokeetan antolatzen dira, irakurritako blokeak erreserb-poolera sartzen dira, eta egoera egonkorrean ez da esleigailua behin eta berriz deitzen.

  Bloke barruko ildo bakoitzak `WRITE`, `READ` eta `DESTROY` egoerak ditu; azken irakurleak bloke osoa birkokatzen du.

  Ekoizleek CAS bidez esleitzen dute txartel-zenbakia; bloke barruko azken ildo erabilgarria esleitu dion ekoizleak hurrengo blokea instalatzen du balioa idatzi aurretik, eta, horrela, kontsumitzaileak hurrengo blokea bilatzean ez du birkokatutako bloke bat gaindituko.

  `MpscSeg`-eko kontsumitzaileek argitaratutako ildoak baino ez dituzte irakurtzen; `MpmcSeg`-eko kontsumitzaileek lehenik txartel-zenbakia esleitzen dute, eta gero itxaroten dute dagokion ekoizleak balioa idazteko.

  MPMC mugabekoak, gainera, ekoizle-hari bakoitzaren arabera bide bereizita dituen `MpmcShardSeg` du: bide bakoitza ilara segmentatu independente bat da, eta bakoitzak birkokatzeko protokolo osoa gordetzen du; ekoizleek eta kontsumitzaileek ez dute txartel-zenbakiaren ilara bera partekatzen, eta kontsumitzaileek `used` bit-maparen arabera erabilitako bideak baino ez dituzte eskaneatzen.

  Bideak beharrezkaz instalatzen dira, eta bakoitzak erreserb-bloke gutxi batzuk baino ez ditu cachetan gordetzen; erabiltzen ez diren bideei ez zaizkie mezu-blokeak esleitzen.
- Abandikatze bandera: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` hiru egoera mantentzen ditu; `mark_notified` helburua piztuta dagoenean zuzenean itzultzen da, beste baten abandikatzea bidean badago lehen bereizketa onartu arte egon ohi da, atzera eramatea bada berriro bereizten du eta sistema deia abiarazten du, `reset_to_idle` lo egitera lehiakide abandon itzultzen du, abandikatzea galtzea saihesteko.
- Lo atea batua: `SleepGate` atezko egoera, cache-lerroa bete eta `light_barrier` / `heavy_barrier` bikoteak toki bakarrean biltzen ditu, hautatzailearentzat, exekuzio-denboraren nukleoarentzat eta UI zikloarentzat partekatzeko. Egoerak `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: bereizketa egin ondoren lehen `PENDING`-ean gelditzen da, abandikatze arrakastatsua bada `SIGNALED` jartzen da, porerikoa bada `ARMED`-era itzultzen da, beraz bidean dagoen bereizketa ikusten duen aldea onartu arte egon egiten da, ez du iritsi gabeko abandikatzea jakinarazitakotzat hartzen. `AwakeFlag` abandikatze porerikoa bada `NOTIFIED` bita atzera eraman du, saioko berriro ez du bere aurreko markaketa blokeatuko.
- Behin-behineko entrega: `oneshot`-ek `fetch_or` bat erabiltzen du balioa argitaratzeko eta esnatzeko; jasotzaileak behin bakarrik irakurri behar du hartu ahal izateko; waker asinkronoak bertan gordetzen dira, eta berrikusketa errepikakorrek ez dute berriz klonatzen; berrikusketa asinkronoa, jasotze ez-blokeatzailea, jasotzailearen katzela eta drop oinarritutako ixtea onartzen ditu.
- Atzerapena eta aparkalekua: `Backoff` eta `BackoffCfg` biraketa eta utzera bi mailako aurrekontutan aurreratzen dute, balio lehenetsiak arkitektura eta erabilgarri dauden CPU kopuruaren arabera hautatzen dira, `set_cfg` konfigurazio orokorra ordezteko balio du. `park` modulua prozesu-barneko `wait`, `wait_timeout`, `wake_one`, `wake_all` ematen ditu, eta hesi asimetrikoen bikotearekin `Doorbell`.
- Ilara mentzoko interfazea: `RawQueue` sartzea, ateratzea, luzera eta kapasitatea bilatzea batera bateratzen ditu; `RawSelectQueue` `try_select` tokena hartzeko, `read_token` elementua mugitzeko, MPMC implementazioak select fazean tarte okupatzen du.
- Partekatutako memoriaren buruko kokapen harkaitza lokal FNV-1a kalkuluarekin lortzen da, partekatutako eraztunek eta plankoek ez dute hash liburutegirik erabiltzen; `ihash` Windows izendaturiko semafonoen egon taularen cache-rako soilik erabiltzen da.
- Prozesuen arteko itxarpena: `OsSharedPark`-ek [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) traitaren `SharedPark` inplementatzen du; macOS-ek `os_sync_wait_on_address` erabiltzen du, eta Linux-ek `FUTEX_WAIT_BITSET` eta erloju monotonoko epe-muga. `ShmParkTable` eta `ShmParkCtx`-ek itxarpen-kontagailuen taula mapatze partekatuan jartzen dute, eta desplazamenduak mapatzearen oinarriaren arabera kalkulatzen dituzte.
- Partekatutako memoriaren eraztunak eta plankoak: `ShmSpscRing`, `ShmMpscRing` barne pointerak mapaketa oinarriarekiko byte desplazamendu gisa adierazten dituzte, prozesu desberdinetako helbide birtual desberdinetan lotu daitezke; `ShmPagedSlab` orri finkoak, mapa-bitarra eta belaun seqlock erabiliz irudikapen irakurketa ematen du.

## Ezaugarri kontrola

- `default`: `std` eta `shm` biak aktibatzen ditu aldi berean.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` eta (Windows helburuetarako soilik) `ihash` ere aktibatzen ditu. Prozesu-barneko helbide-itxarpena eta txirrina (`park`, `Doorbell`, `OsSharedPark`), `oneshot` behin-behineko entrega, `ShmError`-tik `std::io::Error`-ra bihurketa, eta CPU kopuruaren arabera atzerapena detektatzeko konfigurazioa gehitzen ditu; Windows-eko izendatutako semaforen itxarpen-taulak `ihash` erabiltzen du.
- `shm`: `thiserror` sartzen du. `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` eta `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` gehitzen ditu.
- `spin-stats`: `std` ere aktibatzen du. Hari-bereko atzerapena eta inflight irakurketa-kontagailuak (`spin_stat::Stats`, `take` eta `record_*`) gehitzen ditu, neurtzeko tresnek itxarpena hariaren arabera atribuitu ahal izateko; hautatzailearen kontagailuak `hio_chan::spin_stat`-ean daude. Lehenetsiz desgaituta dago; aktibatuta, atzerapen-urrats bakoitzak zenbait instrukzio gehiago erabiltzen ditu.

`std` desgaituta (`--no-default-features`) dagoenean, pakete osoa `#![no_std]` + `alloc` bidez konpilatzen da: prozesu-barneko begiztak, ildo bakarreko ilarak, ilara segmentatuak, `Backoff`, `AwakeFlag` eta `ShmParkTable`/`ShmParkCtx` erabilgarri jarraitzen dute; atzerapenaren utzera-fasea `core::hint::spin_loop()`-era degradatzen da, eta hesiak hardware-puruko `fence` bidez egiten dira; `park`, `Doorbell`, `OsSharedPark` eta `std::io::Error`-ra bihurketa kentzen dira. `shm` ere desgaituz gero, memoria partekatuko begiztak, memoria partekatuko slabak, `ShmError` eta `thiserror` mendekotasuna ere kentzen dira; orduan mendekotasun-egiturako ez da `std`, `libc` edo `windows-sys` agertzen.

## Fitxategi kokapena

Kanpotik bidearen bidez erreferentziatutako inplementazioek soilik mantentzen dute `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); gainerako moduluei guztia pribatua da, eta elementu publikoak crate-aren goitik modu lauan esportatzen dira.

- `src/lib.rs`: moduluen deklarazioak, ezaugarri kontrola eta esportazio publikoak.
- `src/raw.rs`: `RawQueue` eta `RawSelectQueue` traitak.
- `src/pad.rs`: cache-lerro lerratzearen balia `CachePad`.
- `src/lap.rs`: eraztun mugatuen zenbaki kalkulua eta tarte mapaketa.
- `src/heap.rs`: glibc-en heaparen birkokatzeko taldea txikitzea, askapen bakoitzak `malloc_trim` bat piztea saihesteko.
- `src/shm_util.rs`: memoria partekatuko eremuaren lerrokatzea, antolamenduaren kalkulua eta mugen egiaztapeneko laguntza.
- `src/spsc_ring.rs`: eraztun SPSC mugatua eta banaketa malguren aldaera.
- `src/mpsc_ring.rs`: eraztun MPSC mugatua.
- `src/mpmc_ring.rs`: eraztun MPMC mugatua.
- `src/turn_ring.rs`: `MpscRing` eta `MpmcRing`-ek partekatutako txartel-zenbaki-begizta; barneko mota da, eta ez da kanpora esportatzen.
- `src/seg_spare.rs`: ilara segmentatuetako erreserb-blokeen poola `SparePool` eta bloke-protokoloa `SpareBlock`; barneko motak dira.
- `src/one.rs`: 1eko kapasitateko SPSC, MPSC, MPMC ilarak.
- `src/seg_spsc.rs`: ilara SPSC segmentatu mugalari gabekoa.
- `src/seg_mpsc.rs`: ilara MPSC segmentatu mugalari gabekoa, zenbaki kate bakarra, ekoizleen arteko FIFO globala.
- `src/seg_shard.rs`: MPSC eta MPMC bide-bereizitako ilarak partekatzen dituen bide-mekanismoa: hari-bideen cachea, instalazio lazka-taula, lehen instalazioko lehia, erreserb-blokeen birkokapena, bit-mapen eskaneatzea eta suntsipena (`std` ezaugarria).
- `src/seg_mpsc_shard.rs`: MPSC mugabeko ekoizle-hari bakoitzaren arabera bide-bereizitako bariantza, bide bakoitzak `MpscSeg` independente bat du, hari berean FIFO eta harien artean ordenarik gabea (`std` ezaugarria).
- `src/seg_mpmc.rs`: ilara MPMC segmentatu mugalari gabekoa, zenbaki kate bakarra, ekoizleen arteko FIFO globala.
- `src/seg_mpmc_shard.rs`: MPMC mugabeko ekoizle-hari bakoitzaren arabera bide-bereizitako bariantza, bide bakoitzak `MpmcSeg` independente bat du, kontsumitzaileek bide guztiak eskaneatzen dituzte; hari berean FIFO eta harien artean ordenarik gabea (`std` ezaugarria).
- `src/awake.rs`: hiru-egoerako abandikatze bandera.
- `src/sleep_gate.rs`: lo atea `SleepGate`, bidean dagoen bereizketa egoera `PENDING` barne.
- `src/oneshot.rs`: balio bakarreko elkargun bakana `OneshotTx`, `OneshotRx` eta `oneshot` (`std` ezaugarria).
- `src/backoff.rs`: biraketa eta utzera atzerapena.
- `src/park.rs`: prozesu-barneko helbide-egonda, abandikatzea eta soinu-eragilea (`std` ezaugarria).
- `src/barrier.rs`: esnatze-mugako memoria-hesiak, lau taldetan banatuta.
  - Asimetriko bikotaketa: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linuxek expedited `membarrier` erregistratzean bide beroan hariz hardwareik ez da, Windowsek `compiler_fence` erabiltzen du bide hotzean `FlushProcessWriteBuffers`-kin; `light_barrier_free`-k jakinarazten du zati arinak hariz hardwareik ez duela behar, deitzaileak bi protokolen artean alde bat aukeratzeko.
  - Simetriko SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW ondorengo proba-laguntzaileak: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Gelditze-hariza: `park_fence`.
- `src/park_shared.rs`: prozesuen arteko `SharedPark` mugitzailea (`std` ezaugarria) eta `std` gabe erabilgarri dagoen partekatutako egon taula.
- `src/shm_ring.rs`: partekatutako memoriaren SPSC eta MPSC eraztunak (`shm` ezaugarria).
- `src/shm_slab.rs`: partekatutako memoriaren orri-plakoa (`shm` ezaugarria).
- `src/spin_stat.rs`: hari-bateko atzeratzea eta inflight irakurketa-zenbakiak (`spin-stats` ezaugarria).
- `src/error.rs`: `ShmError` (`shm` ezaugarria).

## Erabilera eta interfazea

Prozesu-barneko erreak, txanda bakarrekoak eta zatitako ilarak guztiek `hio_queue::RawQueue` exekutatzen dute. Bultzaketa eta atera-puntu metodoak `unsafe` dira: deitzaileak ziurtatu behar du ilara bakoitzak baimendutako ekoizle- eta kontsumitzaile-kopurua duela, SPSC ekoizle bat kontsumitzaile bat, MPSC ekoizle asko kontsumitzaile bat, MPMC edozein. `len`, `cap`, `is_empty` eta `is_full` kursor irakurketa-moda bakarrikak dira, partekatzeko seguruak. `MultiProducer` eta `MultiConsumer` markak ilarari ekoizle edo kontsumitzaile asko baimentzen dizkio, goi-mailako kanal puntuen klonak mugatzeko. `LazySpscRing` `RawQueue` bakarrik exekutatzen du; gainerako muga-erreak, txanda bakarreko ilarak eta zatitako ilarak `RawSelectQueue` ere exekutatzen dute, haustailak bi-faseko harrapatzerako erabiltzeko.

### Eraztun mugatuak

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// ZEGURTZATASUNA: Adibide honek ekoizle eta kontsumitzaile bakarra da.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Bertsio osorako `examples/queue_basic.rs`-n (txanda bakarreko errendua eta zatitako ilara ere erakusten du).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` `cap` logika kapasitateko ilarak sortzen ditu.

`SpscRing` eta `LazySpscRing`-k `unsafe push_batch` eta `unsafe pop_batch` eskaintzen dituzte, `MpscRing`-k `unsafe pop_batch` (deitzaileak kontsumitzaile bakarra izan behar du). SPSC-ren `unsafe pop_batch_mapped`-k mapatze itxurak panic egitean ere kontsumitzaile kursorra aurreratzen du, ateratako postuak berriro ez irakurtzen dira; mapatze itxurak ezin du berdin errea deitu. `LazySpscRing`-k lehen idatzi aurretik ez du postu-matriza esleitzen, `is_allocated`-k egoera hori jakinarazten du.

`MpscRing` eta `MpmcRing`-k barruko zenbaki-bilera `TurnRing` partekatzen dute, zenbakiaren arabera postuak kokatzen dira, `Release` postu-markak elementuak argitaratzen ditu asimetriko harizekin (ekoizlea arin hariza, gelditu aldea astun hariza), haustailaren ilara hutsa probarekin parekatuta; `MpscRing`-ren kontsumitzaile aldea bere cache hitza bakarrik idazten du, ez du CAS egiten.

### Tarte bakarreko elkargunak eta ilara segmentatuak

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// ZEGURTZATASUNA: Adibide honek ekoizle eta kontsumitzaile bakarra da.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ez dute kapasiterik jaso, logika kapasitatea 1 finkoa da, egoera eta tarteak egitura barnean inlines daude.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` muga gabeko ilarak sortzen dituzte. `push`-k ez du akatsa itzultzen, baina `unsafe` da, deitzaileak ekoizle bakarra izan behar du; `try_pop`-k ere kontsumitzaile bakarra eskatzen du. `trim_spare`-k gordetako biltegiko blokeak askatzen ditu eta kopurua itzultzen du.

### Abandikatzea, atzerapena eta aparkalekua

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Bidaltzailea: helburua piztuta badago, true itzultzen da, sistema deia ez da behar; abandon bidea onartu gabe bada, bere sistema deia abiarazten du
let already_awake = flag.mark_notified();
// Helburu zikloa: IDLE argitaratu, helburuarekin lehiakide abandon dagoen jakinarazi
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Bertsio osorako `examples/wake_backoff.rs`-n.

`AwakeFlag` `new` `AWAKE` egoera itzultzen du; `set_awake` prozesatuko adispenak ezabatzen ditu, `reset_to_idle` lo egitera joan aurretik `IDLE` argitaratzen du. `mark_notified` abandikatzea gogoratzen du eta ea orain sistema deia behar den jakinarazten du: helburua piztuta dagoenean egia itzultzen du; `NOTIFIED` bita soilik badago, beste bidaltzailerako deia bidean dagoela adierazten du, mugatutako biraketa utzera egon onartu arte, helburua `AWAKE` bihurtzen bada iritsitako bezala hartzen da, bereizketa atzera eramatea bada berriro bereizten du eta gezia itzultzen du, deilekua sistema deia abiarazteko.

`BackoffCfg::new(spin_limit, yield_limit)` aurrekontua zehazten du; `Backoff::new` gauriko konfigurazio orokorra erabiltzen du, `with_cfg` konfigurazio esplizitua erabiltzen du, `with_profile` `HardwareProfile`-tik deribatutako biraketa eta utzera sakonera jaso egiten du, `for_selector_wait` hautatzailearen blokeo egonda-rako balio du. `spin`, `snooze`, `yield_now` sekuentzia aurreratzen dute, `is_done` aurrekontua agortu dela jakinarazten du, `reset` hasi berri egiten du. `set_cfg` prozesu mailako konfigurazioa ordezten du, `active_cfg` efektuko konfigurazioa itzultzen du.

`hio_queue::park` moduluko `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` eragiketak dira. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` eta `park_until` ematen ditu.

### Ilara mentzoko interfazea

`RawQueue` `Item` eta `IS_BOUNDED` definitzen ditu, eta hurrengo metodoak ematen ditu:

- `unsafe try_push_ptr`: pointerretik elementu bat mugitzen du, arrakastan jabetza ilarari transferitzen zaio.
- `unsafe try_push`, `unsafe try_push_one`: balioz bultzatu, akatsean jatorrizko balioa itzuli; deitzaileak ilara horren baimendutako ekoizlea izan behar du. `try_push_one`-k behin bakarrik probatzen du: ilara betean berehalakoz porrotxo, ez du blokeo bidalketa ilara-beti zehaztasun-erloja exekutatzen, asinkro bidalketa eta `try_send`-k beren berrsaio-presuposta kudeatzeko.
- `unsafe try_pop`, `unsafe try_pop_final`: elementua atera; deitzaileak ilara horren baimendutako kontsumitzailea izan behar du, azkena itxaronerako eta aukeratzeko bideak berriro egiaztatzeko.
- `len`, `cap`, `is_empty`, `is_full`: luzera eta kapasitatea bilatzen dira, ilara mugalari gabekoen `cap` `None` itzultzen du.

`RawSelectQueue` `Token` eta `CLAIM_ON_SELECT` gehitzen ditu, eta hauek ematen ditu:

- `unsafe try_select`: hurrengo irakurgai elementua aukeratzeko saiatu eta tokena itzuli; `CLAIM_ON_SELECT` egia denean postua ere erreserbatzen du.
- `unsafe read_token`: tokenaren arabera elementua kanpora ateratzen du.
- `unsafe drop_token`: irakurri gabeko tarte okupazio tokena baztertzen du; `CLAIM_ON_SELECT` egia bada deia behar da.

`MpmcRing`, `OneMpmc`, `MpmcSeg` eta `MpmcShardSeg`-ren `CLAIM_ON_SELECT` egia da, gainerako inplementazioetan faltsua.

`CachePad<T>` balioa cache-ertzaren araberan lerrokatzen du, `CachePad::new` eraikitzen du, publiko eremua balio barnekoa zuzenean darama.

### Prozesuen arteko egonda

`OsSharedPark`-k `hio_trait::SharedPark`-ren `wait_u32`, `wake_one` eta `wake_all` exekutatzen ditu. macOS-ek `dlsym` bidez `os_sync_wait_on_address` aztertzen du, Linuxek `FUTEX_WAIT_BITSET` eta erloj monotoniko muga erabiltzen ditu, Miri prozesu-barneko taula erabiltzen du; beste sistemek `Unsupported` itzultzen dute. Prozesu-barneko taulak helbidearen arabera ontziak sortzen ditu, `wake_one`-k ontzia osoa pizten du, ontzi barneko beste itxarotzaileek beren balioak berriro egiaztatzen dute eta berriro gelditzen dira, helbide gatazkek ez dute esertoa galduko.

`ShmParkTable<BUCKET>` partekatutako eskualde buruko itxaron-zenbaketa-taula da, `magic`, `region_hash` eta `wait_cnt_li` ditu, `init_in_place(region_hash)`-k hasieratzen du. Ontzi bakoitzaren hitza errotazio epoka goiko 16 bitetan, epoka uneko itxaron-zenbaketa beheko 16 bitetan. Windowsek prozesu arteko itxarona `epoch & 15` bidez 16 izendutako semaforo errotatzen ditu, ontzi bereko helbide desberdinek ez dute elkarren esertoa lapurtzen.

`ShmParkCtx::new(table, base_addr)` itxaron-taula eta prozesu uneko mapeamendu oinarria lotzen ditu, `rel_offset` atomo helbidea mapeamendu barruko desplazamendua bihurtzen du. Windowsean testuinguru horrek prozesu arteko itxaronetarako irekitako izendutako semaforo errematazuak mantentzen ditu, testuingurua suntsitzean `CloseHandle` bateratu, ez da prozesu-mailako cache iraunkorrik geratzen.

### Partekatutako memoriaren eraztunak eta orri-egiturak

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

Bertsio osorako `examples/shm_ring.rs`-n.

`ShmSpscRing` eta `ShmMpscRing` moten partekatutako eremuko oinarri-helbidea gutxienez 128 bidean alineatua egon behar da; `ShmRingHdr`, `ShmProducerLine` eta `ShmConsumerLine` hurrenez hurren 0, 128 eta 256 desplazamenduetan daude. Bi eraztunen elementu-motek `Copy` gauzatu behar dute; `ShmPagedSlab`-ek, berriz, `ShmPlain` behar du, hau da, padding-ik gabeko, adierazlerik gabeko eta bit-eredu edozein balioduena den `Copy` mota; eskalarak eta arrayak dagoeneko gauzatuak daude. `usize` eta `isize` bi aldeek hit-zabalera bera erabiliz erabiltzen dira; arkitektura desberdinen artean partekatzeko, zabalera finkoko motak erabili behar dira.

`#[repr(C)]` dekoratibadun egitura pertsonalizatuek atalek padding-ik ez badute, bere kabuz gauza dezakete:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SEGURTASUNA: atalak estu antolatuta daude, padding-ik gabe; zenbaki guztien bit-ereduak baliozkoak dira.
unsafe impl ShmPlain for Row {}
```

Konstruktzioa eta lotzea:

- `required_byte_len(cap)` zehazki byte kopurua itzultzen du.
- `init_in_slice` idazteko tartean inicializatzen du.
- `unsafe init_raw` mapaketa pointer mentzoan inicializatzen du.
- `unsafe attach_raw` eta `unsafe attach_shm` inicializatutako mapaketa gainean lotzen dute; `attach_shm` `hio_trait::ShmRegion` jaso egiten du.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` ematen ditu. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` ematen ditu.

SPSC eraztunak ekoizle eta kontsumidore egoera bereizten ditu, lan-prozesu bakoitzaren PID-entzat eraztun bakarra erabiltzeko egokia da. MPSC eraztunek ekoizle elkar-trust aipatzen dute: ekoizleak `tail` bereizi ondoren, `slot.turn` argitaratu aurretik erorita bada, kontsumidorea amaitu gabeko tarte horretan geldituko da.

`ShmPagedSlab<T: ShmPlain>`-ek aurremapatutako eremu finko batean zatiak esleitzen ditu, eta `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` eta `for_each_live` eskaintzen ditu.

`update`-ren itxi-puntuak panic bat jasan badu, zatia eguneratu aurreko `TAG_LIVE` egoerara itzultzen da; karga ez da aldatzen, eta antzinako manipulagailuak balioz jarraitzen du. Esleitutako zatiak zuzentzen ditu `free` atzeratu batek akatsiz garbitutako bit-map-eko bitak.

Idazleak `alloc` edo `update` egiten ari zela huts eginez gero, zati hori betiko idazketa-egoeran geratzen da: `free`, `update` eta `try_read_snapshot` funtzioek huts egiten dute beti, eta zati hori ez da berriz esleituko. Eraztunaren aldeko hutsaldi-mugak `src/shm_ring.rs`-ko moduluko dokumentazioan azaltzen dira; slabaren aldekoa, berriz, puntu hau da.

Zati-egoerak `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` eta `TAG_RETIRED` etiketek adierazten dituzte; belaunaldia `SHM_GEN_MAX`-era iristean, zatiak betiko erretiratzen da. `ShmHandle`-k orri-zenbakia, zati-zenbakia eta belaunaldia bildu egiten ditu, eta `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` eta `from_u64` eskaintzen ditu.

`ShmError`-k `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` eta `SlabFull` barne hartzen ditu. `ShmSlabHdr` esportatutako slab-ko buru-egitura da; zati-egiturak ez dira kanpora esportatzen.

## Prestazio-ebaluazioaren xehetasunak

${ ./bench/detail.md }
