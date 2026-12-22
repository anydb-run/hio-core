# hio_queue

Bezúmkové fronty a komponenty medziprocesovej zdieľanej pamäte v runtime hio. Poskytuje ohraničené kruhy, odovzdanie s kapacitou 1, neobmedzené segmentované fronty, ako aj kruhy a stránkové slabky na zdieľaných pamäťových mapovaniach. Budičová strana poskytuje trištátové vlajky, backoff s ohľadom na topológiu, čakanie na adresu v procese a medziprocesové riadenie prostredníctvom futexu a wait-on-address.

Fronty samotné používajú iba atomárne operácie; parkovanie a budenie prebiehajú cez systémové volania platformy, na systémoch bez prímítív čakania na adrese sa prepína do sudovej tabuľky podmienkových premenných v procese. V procese – kruhy, jednotlivé sloty a segmentované fronty – sa jednotne zoskupujú do rozhrania `RawQueue`; selektory a čakací logik nemusí rozlišovať konkrétne typy fronty.

## Vyhodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Izolácia cache riadkov: `CachePad` zarovna podľa veľkosti cache riadku cieľovej architektúry (x86_64, aarch64, arm64ec, powerpc64 = 128 B), kurzory výrobcu a spotrebiteľa sú umiestnené v rôznych riadkoch, aby sa predišlo falošnému zdieľaniu.
- Ohraničené prstence: pole slotov `SpscRing`, `MpscRing`, `MpmcRing` je rozvrhnuté podľa logickej kapacity, čísla lístkov preskakujú nepoužité koncové pozície v každom kole, výrobca na rýchlej ceste nečíta kurzor spotrebiteľa. `SpscRing` a `LazySpscRing` podporujú hromadné vkladanie a vyberanie, `MpscRing` podporuje hromadné vyberanie; `LazySpscRing` nealokuje pamäť slotov pred prvým zápisom.
- Jedno-slotové odovzdanie: `OneSpsc` používa jeden slot a atómové stavové slovo, `OneMpsc` a `OneMpmc` používajú dva sloty a čísla lístkov; logická kapacita je fixná na 1, úložisko je inline, nealokuje sa heapová pamäť.
- Segmentované fronty: `SpscSeg`, `MpscSeg`, `MpmcSeg` majú neobmedzenú kapacitu, správy sa organizujú do blokov, prečítané bloky vstupujú do rezervačného poolu, v stabilnom stave sa nevolá alokátor opakovane.

  Každý slot v bloku má stavy `WRITE`, `READ`, `DESTROY`; celý blok sa likviduje posledným čitateľom.

  Producent CAS-om prevzme lístok; producent, ktorý si prevzal posledný dostupný slot v bloku, nainštaluje nasledujúci blok pred zapísaním hodnoty, takže konzument pri hľadaní nasledujúceho bloku nepreskočí už likvidovaný blok.

  Konzument v `MpscSeg` číta iba publikované sloty; konzument v `MpmcSeg` najprv prevzme lístok a potom čaká, kým príslušný producent nenapíše hodnotu.

  Neobmedzený MPMC okrem toho má aj rozšachetovaný podľa vlákna producenta `MpmcShardSeg`: každý pruh je nezávislá segmentovaná fronta, každý si udržiava celý protokol likvidácie, producenti aj konzumenti sa už nesnažia o tú istú lístkovú radu, konzument podľa bitmapy `used` skenuje iba použité prúhy.

  Prúhy sa inštalujú na vyžiadanie, každý si udržiava iba malé množstvo rezervačných blokov; nepoužité prúhy nealokujú bloky správ.
- Vlajka prebudenia: `AwakeFlag` udržiava tri stavy `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` priamo vráta, keď je cieľ už vzbudený, ak zistí, že prebudenie iného je stále v preprave, najprv čaká na dokončenie uznania, pri odvolaní sa znova uzna a spustí systémové volanie; `reset_to_idle` vráta prebudenie, ktoré súťažilo so spánkom, čím sa predíde strate prebudenia.
- Jednotná spacia brána: `SleepGate` zoskupuje bránkový stav, výplň cache riadku a pár `light_barrier` / `heavy_barrier` na jednom mieste, zdieľané selektorom, jadrom runtime-u a UI slučkou. Stavy sú `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: po uznaní najprv stojí na `PENDING`, pri úspešnom prebudení sa nastaví `SIGNALED`, pri neúspechu sa vráti na `ARMED`, preto strana, ktorá vidí uznanie v preprave, bude čakať na jeho dokončenie a nebudú považovať nedostavené prebudenie za už notifikované. `AwakeFlag` pri neúspešnom prebudení odvolá bit `NOTIFIED`, opakovanie tak nebude blokované vlastnou predchádzajúcou znacou.
- Jednorazové odovzdanie: `oneshot` jedným `fetch_or` publikuje hodnotu a spustí budenie, prijímačka jedným prečítaním hodnotu odovzme; asynchrónny budič sa skladá inline, opakové opytovanie sa neopakovane neklonuje, podporuje asynchrónne opytovanie, neblokovanie prijmu, zrušenie na strane prijímačky a uzavretie založené na drop.
- Spätné ustupovanie a parkovanie: `Backoff` a `BackoffCfg` postupujú podľa dvoch úrovní rozpočtu – rotácie a predania, predvolené hodnoty sa vyberajú podľa architektúry a počtu dostupných CPU, `set_cfg` môže prepísať globálnu konfiguráciu. Modul `park` ponúka v procese `wait`, `wait_timeout`, `wake_one`, `wake_all` a `Doorbell` s párovanou asymetrickou bariérou.
- Rozhranie surovej fronty: `RawQueue` jednotne vkladanie, vyberanie, dĺžku a pýtanie kapacity; `RawSelectQueue` používa `try_select` na získanie tokenu a `read_token` na presunutie prvku, implementácia MPMC obsadzuje slot v fáze select.
- Otlačok rozloženia hlavičky zdieľanej pamäte sa počíta lokálnym FNV-1a, zdieľané prstence a slab nepoužívajú hašovaciu knižnicu; `ihash` sa používa iba pre cache čakacej tabuľky pomenovaných semáforov v Windows.
- Medziprocesové čakanie: `OsSharedPark` implementuje [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) `SharedPark`, macOS používa `os_sync_wait_on_address`, Linux používa `FUTEX_WAIT_BITSET` a monotonické hodiny s limitom času. `ShmParkTable` a `ShmParkCtx` umiestnia tabuľku počítadiel čakania do zdieľaného mapovania a vypočítajú posun podľa základnej adresy mapovania.
- Zdieľané prstence a slab v zdieľanej pamäti: `ShmSpscRing` a `ShmMpscRing` vyjadrujú vnútorné ukazovatele ako bájtový offset relatívny k základnej adrese mapovania, môžu sa pripojiť na rôznych virtuálnych adresách v rôznych procesoch; `ShmPagedSlab` ponúka snímkové čítanie pomocou fixných strán, bitového obrazu a generovaného seqlocku.

## Bránkovanie vlastností

- `default`: súčasne aktivuje `std` aj `shm`.
- `std`: aktivuje aj `hio_trait/std`, `thiserror?/std`, `libc` a (len pre cieľ Windows) `ihash`. Nové: čakanie na adresu v procese a dverný zvon (`park`, `Doorbell`, `OsSharedPark`), jednorazové odovzdanie `oneshot`, konverzia `ShmError` do `std::io::Error`, ako aj zisťovanie konfigurácie backoff podľa počtu jadier CPU; tabuľka čakania menovaných semaforov na Windows používa `ihash`.
- `shm`: privedie `thiserror`. Nové: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` a `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: aktivuje aj `std`. Nové: vláknomiestne počítadlá backoff a bežiacich čítaní (`spin_stat::Stats`, `take` a `record_*`), pre meracie nástroje na priradenie čakania konkrétnemu vláknu; selektorové počítadlá sú v `hio_chan::spin_stat`. Výchozoje vypnuté; po zapnutí každý krok backoff prinesie o niekoľko inštrukcií viac.

Vypnutím `std` (`--no-default-features`) sa celý balík kompiluje s `#![no_std]` + `alloc`: kruhy v procese, fronty s jediným slotom, segmentované fronty, `Backoff`, `AwakeFlag` a `ShmParkTable`/`ShmParkCtx` zostávajú dostupné, fáza odovzdania backoff sa zhoršuje na `core::hint::spin_loop()`, bariery prechádzajú čistým hardvérovým `fence`; `park`, `Doorbell`, `OsSharedPark` a konverzia do `std::io::Error` sa odstránia. Ďalším vypnutím `shm` sa odstránia zdieľané pamäťové kruhy, zdieľané pamäťové slabky, `ShmError` a závislosť na `thiserror`; v tomto bode strom závislostí neobsahuje `std`, `libc` ani `windows-sys`.

## Struktúra súborov

`pub mod` si udržiavajú len implementácie odkazované externým cestou (`backoff`, `barrier`, `park`, `spin_stat`); zvyšné moduly sú súkromné, verejné položky sa jednotne exportujú z koreňa crate.

- `src/lib.rs`: deklarácie modulov, bránkovanie vlastností a verejné exporty.
- `src/raw.rs`: trait `RawQueue` a `RawSelectQueue`.
- `src/pad.rs`: zabalenie pre zarovnanie na cache riadok `CachePad`.
- `src/lap.rs`: výpočet čísel lístkov a mapovanie pozícií slotov pre ohraničené prstence.
- `src/heap.rs`: zníženie dávkovania likvidácie kópy v glibc, aby sa pri každom uvoľnení nevolal `malloc_trim`.
- `src/shm_util.rs`: pomocníky zarovnania, výpočtu rozloženia a overovania hraníc pre zdieľanú oblasť.
- `src/spsc_ring.rs`: ohraničený prstenc SPSC a lazká alokačná varianta.
- `src/mpsc_ring.rs`: ohraničený prstenc MPSC.
- `src/mpmc_ring.rs`: ohraničený prstenc MPMC.
- `src/turn_ring.rs`: spoločný lístkový kruh pre `MpscRing` a `MpmcRing`, interný typ, nie je externé exportovaný.
- `src/seg_spare.rs`: rezervačný pool blokov `SparePool` a protokol blokov `SpareBlock` pre segmentované fronty, interný typ.
- `src/one.rs`: fronty SPSC, MPSC, MPMC s kapacitou 1.
- `src/seg_spsc.rs`: neohraničená segmentovaná fronta SPSC.
- `src/seg_mpsc.rs`: neohraničená segmentovaná fronta MPSC, jednotný reťazec lístkov, globálne FIFO naprieč výrobmi.
- `src/seg_shard.rs`: spoločný mechanizmus pruhov pre rozšachetované fronty MPSC a MPMC: cache pruhov podľa vlákna, lenivá inštalačná tabuľa, zátek prvej inštalácie, likvidácia rezervačných blokov, skenovanie bitmapy a zničenie (funkcia `std`).
- `src/seg_mpsc_shard.rs`: rozšachetovaná podľa vlákna producenta varianta neobmedzenej MPSC, každý pruh je nezávislý `MpscSeg`, vo vnútri toho istého vlákna FIFO, medzi vláknami bez poradia (funkcia `std`).
- `src/seg_mpmc.rs`: neohraničená segmentovaná fronta MPMC, jednotný reťazec lístkov, globálne FIFO naprieč výrobmi.
- `src/seg_mpmc_shard.rs`: rozšachetovaná podľa vlákna producenta varianta neobmedzeného MPMC, každý pruh je nezávislý `MpmcSeg`, konzument skenuje všetky prúhy; vo vnútri toho istého vlákna FIFO, medzi vláknami bez poradia (funkcia `std`).
- `src/awake.rs`: trojtátová vlajka prebudenia.
- `src/sleep_gate.rs`: spacia brána `SleepGate`, vrátane stavu `PENDING` pre uznanie v preprave.
- `src/oneshot.rs`: jednorazové odovzdanie jednej hodnoty `OneshotTx`, `OneshotRx` a `oneshot` (vlastnosť `std`).
- `src/backoff.rs`: spätné ustupovanie rotáciou a predaním.
- `src/park.rs`: čakanie na adresu v procese, prebudenie a dverák (vlastnosť `std`).
- `src/barrier.rs`: pamäťové bariery na hranici budenia, rozdelené do štyroch skupín.
  - Asymetrické párovanie: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Pri registrácii expedovaného `membarrier` v systéme Linux neobsahuje horúca cesta žiadne hardvérové bariéry, zatiaľ čo Windows používa `compiler_fence` spolu s chladnou cestou `FlushProcessWriteBuffers`; `light_barrier_free` hlási, či ľahká polovičná bariéra na danom systéme nevyžaduje hardvérovú bariéru, aby si volajúci mohol vybrať medzi oboma protokolmi.
  - Symetrické SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pomocné sondovanie po RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkovacia bariéra: `park_fence`.
- `src/park_shared.rs`: ovládanie `SharedPark` naprieč procesmi (vlastnosť `std`) a zdieľaná čakacia tabuľka bez `std`.
- `src/shm_ring.rs`: prstence SPSC a MPSC v zdieľanej pamäti (vlastnosť `shm`).
- `src/shm_slab.rs`: stránkovaný slab v zdieľanej pamäti (vlastnosť `shm`).
- `src/spin_stat.rs`: lokálne odľahčovanie vlákna a počítadlá rozpracovaných prečítaní (funkcia `spin-stats`).
- `src/error.rs`: `ShmError` (vlastnosť `shm`).

## Použitie a rozhrania

Kruhové, jednokanálové aj segmentované fronty v rámci procesu implementujú `hio_queue::RawQueue`. Metódy na vkladanie a odoberanie sú `unsafe`: volajúci musí zabezpečiť, aby každá fronta mala iba povolený počet výrobcov a spotrebiteľov — SPSC: jeden výrobca a jeden spotrebiteľ, MPSC: viacerí výrobcovia a jeden spotrebiteľ, MPMC: ľubovoľný počet. `len`, `cap`, `is_empty` a `is_full` sú len čítateľné kurzory, ktoré možno bezpečne zdieľať. Označenia `MultiProducer` a `MultiConsumer` označujú, že fronta povoľuje viacerých výrobcov alebo spotrebiteľov; nadradené kanály na tomto základe obmedzujú klonovanie rukovätí koncových bodov. `LazySpscRing` implementuje iba `RawQueue`; ostatné ohraničené kruhové, jednokanálové a segmentované fronty zároveň implementujú `RawSelectQueue`, aby selektor mohol vykonávať dvojštádiové odoberanie.

### Ohraničené prstence

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// BEZPEČNOSŤ: Tento príklad je jediným výrobcom aj spotrebiteľom.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Úplnú spustiteľnú verziu nájdete v `examples/queue_basic.rs` (ukazuje sa v nej prenos v jednokanálovej fronte aj segmentovaná fronta).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` vytvorí frontu s logickou kapacitou `cap`.

`SpscRing` a `LazySpscRing` poskytujú `unsafe push_batch` a `unsafe pop_batch`; `MpscRing` poskytuje `unsafe pop_batch` (volajúci musí byť jediným spotrebiteľom). `unsafe pop_batch_mapped` v SPSC posúva kurzor spotrebiteľa aj v prípade panicu mapovacej závierky; už prevzaté sloty sa nebudú načítavať znova. Mapovacia závierka nesmie opätovne volať ten istý kruh. `LazySpscRing` pred prvým zápisom nepridelí pole slotov; stav jeho pridelenia hlási `is_allocated`.

`MpscRing` a `MpmcRing` zdieľajú interný kruh čísel lístkov `TurnRing`, podľa ktorého lokalizujú sloty. Prvky zverejňujú pomocou značiek slotov typu `Release` a asymetrických bariér (ľahká bariéra pre výrobcu, ťažká bariéra pre čakajúceho spotrebiteľa), ktoré sú spárované so zisťovaním prázdnej fronty selektorom; spotrebiteľská strana `MpscRing` zapisuje iba do vlastnej vyrovnávacej pamäte a nepoužíva CAS.

### Jedno-slotové odovzdanie a segmentované fronty

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// BEZPEČNOSŤ: Tento príklad je jediným výrobcom aj spotrebiteľom.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` neprijímajú kapacitu, logická kapacita je fixná na 1, stav a slot sú inline vo štruktúre.

`SpscSeg::new()`, `MpscSeg::new()` a `MpmcSeg::new()` vytvárajú neohraničené fronty. `push` nevracia chybu, ale je `unsafe`, pretože volajúci musí byť jediným výrobcom; `try_pop` rovnako vyžaduje jediného spotrebiteľa. `trim_spare` uvoľní bloky v záložnom zásobníku a vráti ich počet.

### Prebudenie, spätné ustupovanie a parkovanie

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Odosielateľ: ak je cieľ už vzbudený, vráti true, bez systémového volania; ak je prebudenie v preprave nedokončené, sám spustí systémové volanie
let already_awake = flag.mark_notified();
// Cieľová slučka: publikuje IDLE, vráti, či existuje prebudenie v súťaži s ním
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Úplnú spustiteľnú verziu nájdete v `examples/wake_backoff.rs`.

`new` pre `AwakeFlag` vráti stav `AWAKE`; `set_awake` odstráni čakajúcu notifikáciu, `reset_to_idle` pred spánkom publikuje `IDLE`. `mark_notified` zaznamená prebudenie a hlási, či je tento raz potrebné systémové volanie: keď je cieľ vzbudený, vráti pravdu; ak je nastavený len bit `NOTIFIED`, znamená to, že volanie iného odosielateľa je stále v preprave – najprv ohraničená rotácia s predaním čaká na jeho dokončenie, ak cieľ prejde do `AWAKE`, považuje sa za dostavené, ak sa uznanie odvolá, znova sa uzna a vráti sa falošné, odosielateľ spustí systémové volanie.

`BackoffCfg::new(spin_limit, yield_limit)` určí rozpočet; `Backoff::new` používa aktuálnu globálnu konfiguráciu, `with_cfg` používa explicitnú konfiguráciu, `with_profile` prijíma hĺbku rotácie a predania odvodenú z `HardwareProfile`, `for_selector_wait` slúži na blokujúce čakanie selektora. `spin`, `snooze`, `yield_now` posúvajú sériu, `is_done` hlási vyčerpanie rozpočtu, `reset` začína odznova. `set_cfg` prepíše procesovú konfiguráciu, `active_cfg` vráti aktuálne platnú konfiguráciu.

`wait`, `wait_timeout`, `wake_one`, `wake_all` modulu `hio_queue::park` operujú s `AtomicU32`. `Doorbell` ponúka `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` a `park_until`.

### Rozhranie surovej fronty

`RawQueue` definuje `Item` a `IS_BOUNDED` a ponúka tieto metódy:

- `unsafe try_push_ptr`: presunie prvek z ukazovateľa, pri úspechu vlastníctvo prejde na frontu.
- `unsafe try_push`, `unsafe try_push_one`: vložia hodnotu; v prípade neúspechu vrátia pôvodnú hodnotu. Volajúci musí byť výrobcom povoleným pre danú frontu. `try_push_one` vykoná iba jedno skúšanie: pri plnom kruhu okamžite zlyhá a nespustí odľahčené točenie blokujúceho odosielateľa, takže asynchrónne odosielanie a `try_send` si môžu samy riadiť rozpočet na opakovanie.
- `unsafe try_pop`, `unsafe try_pop_final`: odoberú prvok. Volajúci musí byť spotrebiteľom povoleným pre danú frontu; druhá verzia slúži na opätovnú kontrolu v čakacej a výberovej ceste.
- `len`, `cap`, `is_empty`, `is_full`: pýtanie dĺžky a kapacity, `cap` pre neohraničenú frontu vráti `None`.

`RawSelectQueue` pridáva `Token` a `CLAIM_ON_SELECT` a ponúka:

- `unsafe try_select`: pokúsi sa vybrať nasledujúci čitateľný prvok a vráti token; ak je `CLAIM_ON_SELECT` nastavené na true, zároveň zaberie slot.
- `unsafe read_token`: vyberie prvek podľa tokenu.
- `unsafe drop_token`: zahodí nečítaný token so obsadeným slotom; pri `CLAIM_ON_SELECT` true je volanie nevyhnutné.

`CLAIM_ON_SELECT` je true pre `MpmcRing`, `OneMpmc`, `MpmcSeg` a `MpmcShardSeg`; v ostatných implementáciách je false.

`CachePad<T>` vyrovná hodnotu na hranicu vyrovnávacej pamäte; vytvára sa pomocou `CachePad::new` a verejné polia priamo obsahujú vloženú hodnotu.

### Medziciprocesové čakanie

`OsSharedPark` implementuje `wait_u32`, `wake_one` a `wake_all` z `hio_trait::SharedPark`. macOS používa `dlsym` na vyhľadanie `os_sync_wait_on_address`, Linux používa `FUTEX_WAIT_BITSET` spolu s časovým limitom z monotónnych hodín a Miri používa internú tabuľku procesu; na ostatných systémoch sa vráti `Unsupported`. Interná tabuľka procesu rozdeľuje záznamy do kôšikov podľa hashu adresy; `wake_one` zobudí celý kôšik, pričom ostatné čakajúce položky v ňom po opätovnej kontrole vlastných hodnôt znovu zablokujú. Konflikt adresy nepripraví o budenie.

`ShmParkTable<BUCKET>` je tabuľka počtu čakajúcich umiestnená na začiatku zdieľanej oblasti; obsahuje `magic`, `region_hash` a `wait_cnt_li`. `init_in_place(region_hash)` dokončí jej inicializáciu. V slove každého kôšika sú vysokých 16 bitov určených na striedanie epoch a nízkych 16 bitov na aktuálny počet čakajúcich v danej epoche. Pri medziprocesovom čakaní na Windows sa podľa `epoch & 15` strieda 16 menovaných semaforov; rôzne adresy v rovnakom kôšiku si navzájom neukradnú budenie.

`ShmParkCtx::new(table, base_addr)` viaže tabuľku čakania na mapovaciu základnú adresu aktuálneho procesu; `rel_offset` prevádza atomickú adresu na posun v rámci mapovania. Na Windows tento kontext udržiava rukoväti menovaných semaforov otvorených pre medziprocesové čakanie a pri zničení kontextu ich všetky zavrie pomocou `CloseHandle`; trvalá vyrovnávacia pamäť na úrovni procesu sa už nepoužíva.

### Zdieľané prstence a stránkované štruktúry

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

Úplnú spustiteľnú verziu nájdete v `examples/shm_ring.rs`.

`ShmSpscRing` a `ShmMpscRing` majú základnú adresu zdieľanej oblasti zarovnanú minimálne na 128 bajtov; `ShmRingHdr`, `ShmProducerLine` a `ShmConsumerLine` sa nachádzajú na posunoch 0, 128 a 256. Oba prstence vyžadujú, aby typ prvku implementoval `Copy`; `ShmPagedSlab` vyžaduje `ShmPlain`, teda `Copy` typ bez paddingu a bez ukazovateľov, pri ktorom sú platné ľubovoľné bitové vzory; skaláre a polia sú už implementované. `usize` a `isize` sa používajú za predpokladu, že obe strany majú rovnakú šírku slova; pri zdieľaní naprieč architekturami je nutné použiť celočíselné typy s pevnou šírkou.

Vlastné štruktúry s `#[repr(C)]` si môžu implementovať rozhranie samy, ak ich polia nemajú padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Polia sú úzko usporiadané bez paddingu, všetky bitové vzory celočíselných hodnôt sú platné.
unsafe impl ShmPlain for Row {}
```

Konštrukcia a pripojenie:

- `required_byte_len(cap)` vráti presný počet bajtov.
- `init_in_slice` inicializuje v zapisovateľnom výbere (slice).
- `unsafe init_raw` inicializuje na surovom ukazovateli mapovania.
- `unsafe attach_raw` a `unsafe attach_shm` pripojia na inicializované mapovanie; `attach_shm` prijíma `hio_trait::ShmRegion`.

`ShmSpscRing` ponúka `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` ponúka `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Prstenc SPSC izoluje stav výrobcu a spotrebiteľa, vhodný na použitie jedného prstenca na PID pracovného procesu. Prstenc MPSC predpokladá vzájomnú dôveru výrobcov: ak výrobca zlyhá po uznaní `tail` a pred publikáciou `slot.turn`, spotrebiteľ sa zastaví na tomto nedokončenom sloti.

`ShmPagedSlab<T: ShmPlain>` rozdeľuje sloty v pevnej predmapovanej oblasti a poskytuje `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` a `for_each_live`.

Ak uzáver v `update` spadne, slot sa obnoví do stavu `TAG_LIVE` zo stavu pred aktualizáciou, záťaž nie je zmenená a starý handle zostáva platný. Udelené sloty opravujú bit v bitovom mape, ktorý oneskorené `free` nesprávne vyčistilo.

Ak zapisovateľská strana spadne v polovici `alloc` alebo `update`, slot zostane navždy v stave zapisovania: `free`, `update` a `try_read_snapshot` preň vždy zlyhajú a tento slot už nebudе pridelovaný. Hranice pri zlyhaní pre prstencovú stranu sú uvedené v dokumentácii modulu v `src/shm_ring.rs`; pre slabovú stranu je to práve tento odsek.

Stav slotu je označený značkami `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` a `TAG_RETIRED`; po dosiahnutí generácie `SHM_GEN_MAX` sa slot trvalo vyberie z prevádzky. `ShmHandle` zapakuje číslo stránky, číslo slotu a generáciu a poskytuje `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` a `from_u64`.

`ShmError` obsahuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` a `SlabFull`. `ShmSlabHdr` je exportovaná štruktúra hlavičky slabu; štruktúra slotu nie je do vonkajšieho sveta exportovaná.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
