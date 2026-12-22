# hio_queue

Lockvrije wachtrijen en cross-process gedeelde-geheugencomponenten voor de hio-runtime. Het biedt begrensde ringen, overdrachten met capaciteit 1, onbegrensde segmentwachtrijen, alsmede ringen en paginerende slabs op gedeelde-geheugensmappings. De wekkingszijde biedt driestatusvlaggen, topologiebewuste backoff, adreswachten binnen processen, en cross-process futex- en wait-on-address-drivers.

De wachtrijen zelf gebruiken alleen atomische operaties; parkeren en wekken lopen via platformsysteemoproepen, en op systemen zonder adresswachtprimitieven wordt teruggevallen op een buckettabel met conditionele variabelen binnen het proces. Ringen, enkele-sloten en segmentwachtrijen binnen processen komen allemaal uit op de `RawQueue`-interface, zodat selector en wachtlogica geen onderscheid hoeven te maken tussen de specifieke wachtrijtypes.

## Prestatie-evaluatie

${ ./bench.md }

## Kernkenmerken

- Cache-lijnisolatie: `CachePad` is uitgelijnd op de cache-lijngrootte van de doelarchitectuur (128 bytes voor x86_64, aarch64, arm64ec en powerpc64). De cursors van producent en consument bevinden zich op verschillende lijnen, waardoor pseudo-sharing wordt vermeden.
- Begrensde ringen: de slotenarrays van `SpscRing`, `MpscRing` en `MpmcRing` zijn ingedeeld volgens de logische capaciteit. Ticketnummers slaan de ongebruikte posities aan het einde van elke ronde over, en de producent leest in het snelle pad de cursor van de consument niet. `SpscRing` en `LazySpscRing` ondersteunen batch-push en batch-pop; `MpscRing` ondersteunt batch-pop. `LazySpscRing` reserveert geen slotgeheugen vóór de eerste schrijfactie.
- Enkele-slotoverdracht: `OneSpsc` gebruikt één slot en een atomisch statuswoord; `OneMpsc` en `OneMpmc` gebruiken twee sloten en ticketnummers. De logische capaciteit is vast op 1, de opslag is inline, en er wordt geen heapgeheugen toegewezen.
- Segmentwachtrijen: de capaciteit van `SpscSeg`, `MpscSeg` en `MpmcSeg` is onbeperkt. Berichten worden in blokken georganiseerd; gelezen blokken gaan naar een reservepool, zodat de allocator in stabiele toestand niet herhaaldelijk wordt aangeroepen.

  Elk slot binnen een blok heeft de statussen `WRITE`, `READ` en `DESTROY`. De laatste lezer haalt het volledige blok op.

  Producenten claimen ticketnummers met CAS. De producent die het laatste beschikbare slot in een blok claimt, installeert het opvolgende blok vóórdat de waarde wordt geschreven, zodat de consument bij het zoeken naar het opvolgende blok geen reeds opgehaalde blokken overslaat.

  De consument van `MpscSeg` leest alleen reeds gepubliceerde sloten; de consument van `MpmcSeg` claimt eerst een ticketnummer en wacht vervolgens tot de bijbehorende producent de waarde heeft geschreven.

  Voor onbegrensde MPMC is er ook `MpmcShardSeg`, die per producentthread een eigen lane heeft: elke lane is een onafhankelijke segmentwachtrij met haar eigen volledige terugwinprotocol. Producenten en consumenten hoeven niet meer te concurreren om dezelfde ticketnummerlijn; de consument scant alleen de gebruikte lanes aan de hand van de `used`-bitmap.

  Lanes worden op aanvraag geïnstalleerd en elke lane cacheert slechts een klein aantal reserveblokken. Ongebruikte lanes krijgen geen berichtblokken toegewezen.
- Wekkingsvlag: `AwakeFlag` onderhoudt de drie statussen `IDLE`, `NOTIFIED` en `AWAKE`. `mark_notified` retourneert direct als het doel al wakker is; als wordt vastgesteld dat een wekking van een ander nog onderweg is, wordt eerst gewacht tot de claim is afgerond. Bij intrekking wordt opnieuw geclaimd en een systeemoproep gestart. `reset_to_idle` retourneert de wekking waarmee werd gestreden bij het in slaap vallen, om verlies van wekkingen te voorkomen.
- Uniforme slaappoort: `SleepGate` bundelt de poortstatus, cache-lijnpadding en de `light_barrier` / `heavy_barrier`-paren op één plek, zodat de selector, de runtime-kern en de UI-lus ze gezamenlijk kunnen gebruiken. De statussen zijn `IDLE`, `ARMED`, `PENDING` en `SIGNALED`: na claimen wordt eerst gewacht in `PENDING`; pas bij een geslaagde wekking wordt de status op `SIGNALED` gezet, en bij een mislukking wordt teruggegaan naar `ARMED`. Wie een lopende claim ziet, wacht dus tot die is afgerond in plaats van een niet-afgeleverde wekking als reeds gemeld te beschouwen. `AwakeFlag` trekt bij een mislukte wekking de `NOTIFIED`-bit in, zodat een nieuwe poging niet wordt geblokkeerd door de eigen vorige markering.
- Eenmalige overdracht: `oneshot` publiceert de waarde en wekt met één enkele `fetch_or`; de ontvanger hoeft slechts één keer te lezen om de waarde op te halen. Asynchrone wakers worden inline opgeslagen en niet opnieuw gekloond bij herhaald pollen. Er wordt ondersteuning geboden voor asynchrone polling, niet-blokkerende ontvangst, annulering door de ontvanger en afsluiting op basis van drop.
- Backoff en parkeren: `Backoff` en `BackoffCfg` vorderen volgens een tweefasig budget van spinnen en opleveren. De standaardwaarden worden gekozen op basis van de architectuur en het aantal beschikbare CPU's; `set_cfg` kan de globale configuratie overschrijven. De `park`-module biedt `wait`, `wait_timeout`, `wake_one` en `wake_all` binnen processen, alsmede `Doorbell` met bijbehorende asymmetrische barriers.
- Ruwe wachtrijinterface: `RawQueue` standaardiseert pushen, poppen en het opvragen van lengte en capaciteit. `RawSelectQueue` gebruikt `try_select` om een token op te halen en `read_token` om elementen te verplaatsen; MPMC-implementaties reserveren in de selectiefase een slot.
- De layoutfingerprint van de gedeelde-geheugenkop wordt lokaal berekend met FNV-1a; de gedeelde ringen en slabs maken geen gebruik van een hashbibliotheek. `ihash` wordt alleen gebruikt voor de cachetabel van de wachttabel voor genaamde semaforen op Windows.
- Cross-process wachten: `OsSharedPark` implementeert `SharedPark` uit [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS gebruikt `os_sync_wait_on_address`; Linux gebruikt `FUTEX_WAIT_BITSET` en een deadline op basis van een monotone klok. `ShmParkTable` en `ShmParkCtx` plaatsen de wachttellingstabel in de gedeelde mapping en rekenen offsets om aan de hand van het mappingbasisadres.
- Gedeelde-geheugenringen en -slabs: `ShmSpscRing` en `ShmMpscRing` representeren interne pointers als byte-offsets ten opzichte van het mappingbasisadres, zodat ze op verschillende virtuele adressen in verschillende processen kunnen worden aangehecht. `ShmPagedSlab` biedt snapshot-lezingen met vaste pagina's, een bitmap en een generationele seqlock.

## Featuregating

- `default`: schakelt zowel `std` als `shm` in.
- `std`: schakelt tevens `hio_trait/std`, `thiserror?/std`, `libc` en (alleen voor Windows-doelen) `ihash` in. Nieuw zijn adreswachten en doorbellen binnen processen (`park`, `Doorbell`, `OsSharedPark`), de eenmalige overdracht van `oneshot`, de conversie van `ShmError` naar `std::io::Error`, en backoff-configuratie die op basis van het aantal CPU's wordt gedetecteerd. De wachttabel voor genaamde semaforen op Windows gebruikt `ihash`.
- `shm`: `thiserror` wordt geïntroduceerd. Nieuw: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` en `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: schakelt bijgevolg `std` in. Nieuwe thread-lokale backoff- en inflight-leestellers (`spin_stat::Stats`, `take` en `record_*`) waarmee meettools wachttijden aan threads kunnen toewijzen; de selectortellers bevinden zich in `hio_chan::spin_stat`. Standaard uitgeschakeld; na inschakeling voegt elke backoff-stap enkele extra instructies toe.

Bij het uitschakelen van `std` (`--no-default-features`) wordt de volledige crate gecompileerd met `#![no_std]` + `alloc`: de ringen binnen het proces, de single-slot-wachtrijen, de segmentwachtrijen, `Backoff`, `AwakeFlag` en `ShmParkTable`/`ShmParkCtx` blijven beschikbaar; de yield-fase van de backoff degradeert naar `core::hint::spin_loop()`; de barrières maken gebruik van pure hardware `fence`; `park`, `Doorbell`, `OsSharedPark` en de conversie naar `std::io::Error` worden verwijderd. Het uitschakelen van `shm` verwijdert daarnaast de shared-memory-ringen, de shared-memory-slab, `ShmError` en de `thiserror`-afhankelijkheid; de afhankelijkheidstree bevat dan geen `std`, `libc` of `windows-sys`.

## Bestandsindeling

Alleen implementaties die extern via paden worden aangeropen, behouden `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); overige modules zijn privé, en openbare items worden uniform vanuit de crate-root plat geëxporteerd.

- `src/lib.rs`: moduladeclaraties, feature-gating en openbare exports.
- `src/raw.rs`: de traits `RawQueue` en `RawSelectQueue`.
- `src/pad.rs`: de cache-line-uitlijnwrapper `CachePad`.
- `src/lap.rs`: ticketberekeningen en slottoewijzing voor de begrensde ring.
- `src/heap.rs`: heap-opruiming en -krimp onder glibc, om te voorkomen dat elke free een `malloc_trim` triggert.
- `src/shm_util.rs`: hulpmiddelen voor uitlijning, lay-outberekening en grensvalidatie van het shared-memory-gebied.
- `src/spsc_ring.rs`: de begrensde SPSC-ring en de variant met luie toewijzing.
- `src/mpsc_ring.rs`: de begrensde MPSC-ring.
- `src/mpmc_ring.rs`: de begrensde MPMC-ring.
- `src/turn_ring.rs`: de ticketring die door `MpscRing` en `MpmcRing` wordt gedeeld; intern type, niet extern geëxporteerd.
- `src/seg_spare.rs`: de reserveblokpool `SparePool` en het blokprotocol `SpareBlock` voor de segmentwachtrij; interne types.
- `src/one.rs`: SPSC-, MPSC- en MPMC-wachtrijen met capaciteit 1.
- `src/seg_spsc.rs`: de onbegrensde SPSC-segmentwachtrij.
- `src/seg_mpsc.rs`: de onbegrensde MPSC-segmentwachtrij, met één ticketketen en globale FIFO over alle producers.
- `src/seg_shard.rs`: het lane-mechanisme dat door de MPSC- en MPMC-gesplitste wachtrijen wordt gedeeld: thread-lokale lane-cache, luie installatietabel, concurrentie bij de eerste installatie, teruggave van reserveblokken, bitmap-scan en vernietiging (`std`-feature).
- `src/seg_mpsc_shard.rs`: een op producer-threads gesplitste variant van de onbegrensde MPSC-wachtrij; per lane een eigen `MpscSeg`; FIFO binnen dezelfde thread, ongeordend tussen threads (`std`-feature).
- `src/seg_mpmc.rs`: de onbegrensde MPMC-segmentwachtrij, met één ticketketen en globale FIFO over alle producers.
- `src/seg_mpmc_shard.rs`: een op producer-threads gesplitste variant van de onbegrensde MPMC-wachtrij; per lane een eigen `MpmcSeg`, de consument scant alle lanes; FIFO binnen dezelfde thread, ongeordend tussen threads (`std`-feature).
- `src/awake.rs`: een wekflag met drie toestanden.
- `src/sleep_gate.rs`: de slaapgate `SleepGate`, inclusief de in-behandeling-nemingsstatus `PENDING`.
- `src/oneshot.rs`: eenmalige overdracht van een enkele waarde via `OneshotTx`, `OneshotRx` en `oneshot` (`std`-feature).
- `src/backoff.rs`: spin- en yield-backoff.
- `src/park.rs`: intra-process wachtijd, wekking en doorbellen (`std`-feature).
- `src/barrier.rs`: geheugenbarrières aan de wekkingsgrens, onderverdeeld in vier groepen.
  - Asymmetrische koppelingen: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Op Linux levert het registreren van een expedited `membarrier` in het hot path nul hardwarebarrières op; op Windows worden `compiler_fence` en het koude pad `FlushProcessWriteBuffers` gebruikt. `light_barrier_free` meldt of de lokale lichte helft geen hardwarebarrières vereist, zodat de aanroeper tussen de twee protocollen kan kiezen.
  - Symmetrische SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Detectiehulpmiddelen na RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkeringsbarrière: `park_fence`.
- `src/park_shared.rs`: de `SharedPark`-driver voor cross-process gebruik (`std`-feature) en een gedeelde wachttabel die ook zonder `std` beschikbaar is.
- `src/shm_ring.rs`: SPSC- en MPSC-ringen in shared memory (`shm`-feature).
- `src/shm_slab.rs`: gepaginateerde slab in shared memory (`shm`-feature).
- `src/spin_stat.rs`: thread-lokale backoff- en inflight-leestellers (`spin-stats`-feature).
- `src/error.rs`: `ShmError` (`shm`-feature).

## Gebruik en interfaces

De ringen, single-slot- en segmentatiewachtrijen binnen een proces implementeren allemaal `hio_queue::RawQueue`. De push- en pop-eindpuntmethoden zijn `unsafe`: de aanroeper moet garanderen dat elke wachtrij slechts het toegestane aantal producers en consumenten heeft – SPSC: één producer en één consument, MPSC: meerdere producers en één consument, MPMC: willekeurig. `len`, `cap`, `is_empty` en `is_full` zijn alleen-lezen cursoren die veilig gedeeld kunnen worden. `MultiProducer` en `MultiConsumer` markeren wachtrijen die meerdere producers of consumenten toelaten; hogere-niveau kanalen beperken hierop het klonen van eindpunthandles. `LazySpscRing` implementeert alleen `RawQueue`; de overige begrensde ringen, single-slot- en segmentatiewachtrijen implementeren tevens `RawSelectQueue`, zodat de selector in twee fasen gegevens kan ophalen.

### Begrensde ringen

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Dit voorbeeld is de enige producer en consument.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

De volledige, uitvoerbare versie staat in `examples/queue_basic.rs` (demonstreert tevens single-slot-overdracht en segmentatiewachtrijen).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` en `MpmcRing::new(cap)` creëren wachtrijen met een logische capaciteit van `cap`.

`SpscRing` en `LazySpscRing` bieden `unsafe push_batch` en `unsafe pop_batch`; `MpscRing` biedt `unsafe pop_batch` (de aanroeper moet de enige consument zijn). De SPSC-methode `unsafe pop_batch_mapped` verschuift de consumentencursor zelfs als de mapping-closure panickt; reeds opgehaalde slots worden niet opnieuw gelezen. De mapping-closure mag niet dezelfde ring opnieuw aanroepen. `LazySpscRing` reserveert de slot-array pas bij de eerste schrijfactie; `is_allocated` geeft deze status weer.

`MpscRing` en `MpmcRing` delen de interne ticketring `TurnRing`, die slots lokaliseert aan de hand van ticketnummers. Elementen worden vrijgegeven via `Release`-slotmarkeringen met asymmetrische barriers (een lichte barrier voor de producerkant, een zwaardere barrier voor de consumentkant), in combinatie met de leeg-wachtrijdetectie van de selector. De consumentenkant van `MpscRing` schrijft alleen naar zijn eigen cache-woord en voert geen CAS uit.

### Single-slot-overdracht en segmentatiewachtrijen

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Dit voorbeeld is de enige producer en consument.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` en `OneMpmc::new()` accepteren geen capaciteit; de logische capaciteit is vast 1, en status en slot zijn inline in de structuur opgeslagen.

`SpscSeg::new()`, `MpscSeg::new()` en `MpmcSeg::new()` creëren onbegrensde wachtrijen. `push` geeft geen fout terug, maar is `unsafe`; de aanroeper moet de enige producer zijn. `try_pop` vereist eveneens een enkele consument. `trim_spare` geeft blokken uit de reservepool vrij en retourneert het aantal.

### Wakker maken, backoff en parkeren

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: retourneert true als het doel al wakker is, zonder systeemoproep; als een onderweg gestarte wake-up nog niet is afgerond, start de sender zelf een systeemoproep
let already_awake = flag.mark_notified();
// Doelloop: publiceert IDLE en retourneert of er een concurrerende wake-up aanwezig is
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

De volledige, uitvoerbare versie staat in `examples/wake_backoff.rs`.

De `new`-methode van `AwakeFlag` retourneert de status `AWAKE`; `set_awake` wist openstaande meldingen, en `reset_to_idle` publiceert `IDLE` vóór het doel in slaap gaat. `mark_notified` registreert de wake-up en geeft aan of deze keer een systeemoproep nodig is: als het doel wakker is, retourneert het true; als alleen de `NOTIFIED`-bit is ingesteld, betekent dit dat de oproep van een andere sender nog onderweg is. Er wordt dan eerst een begrensde spin uitgevoerd om de wachtrij vrij te geven en te wachten tot die is afgerond. Als het doel naar `AWAKE` overschakelt, wordt de melding als afgeleverd beschouwd; als de claim wordt ingetrokken, wordt de claim opnieuw ingesteld en retourneert het false, waarna de aanroeper zelf een systeemoproep moet starten.

`BackoffCfg::new(spin_limit, yield_limit)` specificeert het budget; `Backoff::new` gebruikt de huidige globale configuratie, `with_cfg` gebruikt een expliciete configuratie, `with_profile` neemt een `HardwareProfile` om de spin- en yield-dieptes af te leiden, en `for_selector_wait` wordt gebruikt voor de blokkerende wachttijd van de selector. `spin`, `snooze` en `yield_now` zetten de reeks voort; `is_done` geeft aan of het budget is uitgeput, en `reset` start opnieuw. `set_cfg` overschrijft de procesniveau-configuratie, en `active_cfg` retourneert de geldende configuratie.

De `wait`, `wait_timeout`, `wake_one` en `wake_all`-operaties in het `hio_queue::park`-module werken op `AtomicU32`. `Doorbell` biedt `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` en `park_until`.

### Interface voor ruwe wachtrijen

`RawQueue` definieert `Item` en `IS_BOUNDED` en biedt de volgende methoden:

- `unsafe try_push_ptr`: verplaatst één element vanaf een pointer; bij succes wordt de eigendom overgedragen aan de wachtrij.
- `unsafe try_push` en `unsafe try_push_one`: voegen een element op basis van waarde in; bij een fout wordt de oorspronkelijke waarde teruggegeven. De aanroeper moet een toegestane producer voor deze wachtrij zijn. `try_push_one` inspecteert slechts één keer: als de ring vol is, mislukt de operatie onmiddellijk zonder de spin voor de time-out van de blokkerende sender uit te voeren. Dit is bedoeld voor asynchrone verzending en `try_send`, waarbij de aanroeper zelf het retry-budget beheert.
- `unsafe try_pop` en `unsafe try_pop_final`: halen een element op; de aanroeper moet een toegestane consument voor deze wachtrij zijn. De laatste methode wordt gebruikt voor hercontrole in wacht- en selectiepaden.
- `len`, `cap`, `is_empty` en `is_full`: vragen de lengte en capaciteit op. Voor onbegrensde wachtrijen retourneert `cap` `None`.

`RawSelectQueue` voegt `Token` en `CLAIM_ON_SELECT` toe en biedt:

- `unsafe try_select`: probeert het volgende leesbare element te selecteren en retourneert een token; als `CLAIM_ON_SELECT` true is, wordt tegelijkertijd het slot gereserveerd.
- `unsafe read_token`: verwijdert een element op basis van een token.
- `unsafe drop_token`: verwijdert niet-gelezen tokens die een slot bezetten; moet worden aangeroepen wanneer `CLAIM_ON_SELECT` op `true` staat.

`CLAIM_ON_SELECT` staat op `true` voor `MpmcRing`, `OneMpmc`, `MpmcSeg` en `MpmcShardSeg`; voor de overige implementaties staat het op `false`.

`CachePad<T>` richt waarden uit op cachelijnen. Het wordt geconstrueerd met `CachePad::new` en de openbare velden bevatten de binnenwaarde rechtstreeks.

### Wachten tussen processen

`OsSharedPark` implementeert `wait_u32`, `wake_one` en `wake_all` van `hio_trait::SharedPark`. macOS lost `os_sync_wait_on_address` op via `dlsym`; Linux gebruikt `FUTEX_WAIT_BITSET` met een monotone klokdeadline; Miri gebruikt een tabel binnen het proces. Andere systemen retourneren `Unsupported`. De tabel verdeelt in buckets op basis van de adreshash. `wake_one` wekt de gehele bucket; andere wachtende partijen in de bucket controleren hun eigen waarde en parkeren opnieuw. Door conflicterende adressen gaan wekkeringen niet verloren.

`ShmParkTable<BUCKET>` is een wachttellingstabel aan het begin van het gedeelde gebied, met `magic`, `region_hash` en `wait_cnt_li`. `init_in_place(region_hash)` voltooit de initialisatie. In elk bucketwoord staan de roterende epoch in de bovenste 16 bits en de wachttelling voor de huidige epoch in de onderste 16 bits. Voor inter-proces wachten op Windows worden 16 benoemde semaforen geroteerd op basis van `epoch & 15`; adressen binnen dezelfde bucket kunnen elkaar niet per ongeluk wekken.

`ShmParkCtx::new(table, base_addr)` koppelt de wachttabel aan het mappingsbasisadres van het huidige proces. `rel_offset` rekent een atomair adres om naar een offset binnen de mapping. Op Windows houdt deze context de handles van de benoemde semaforen vast die voor inter-proces wachten zijn geopend; bij het vernietigen van de context worden ze allemaal met `CloseHandle` gesloten. Er is geen permanente caching op procesniveau meer.

### Gedeelde geheugenringen en pagineringstructuren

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

Een volledige, uitvoerbare versie staat in `examples/shm_ring.rs`.

De basisadressen van de gedeelde gebieden van `ShmSpscRing` en `ShmMpscRing` moeten op minstens 128 bytes uitgelijnd zijn. `ShmRingHdr`, `ShmProducerLine` en `ShmConsumerLine` bevinden zich respectievelijk op offset 0, 128 en 256. De elementtypen van beide ringen vereisen `Copy`; `ShmPagedSlab` vereist `ShmPlain`, een `Copy`-type zonder padding of pointers waarvan elk bitpatroon geldig is; scalaire types en arrays zijn geïmplementeerd. `usize` en `isize` worden met dezelfde woordbreedte aan beide zijden gebruikt; bij delen tussen architecturen moeten types met vaste breedte worden gebruikt.

Een structuur met `#[repr(C)]` kan zelf worden geïmplementeerd zolang de velden geen padding bevatten:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Velden zijn compact gerangschikt zonder padding; alle bitpatronen van gehele getallen zijn geldig.
unsafe impl ShmPlain for Row {}
```

Constructie en toevoegen:

- `required_byte_len(cap)` retourneert het exacte aantal benodigde bytes.
- `init_in_slice` initialiseert binnen een beschrijfbare slice.
- `unsafe init_raw` initialiseert op een ruwe mappingpointer.
- `unsafe attach_raw` en `unsafe attach_shm` voegen een reeds geïnitialiseerde mapping toe; `attach_shm` accepteert een `hio_trait::ShmRegion`.

`ShmSpscRing` biedt `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` en `cap`. `ShmMpscRing` biedt `try_push`, `try_pop`, `len`, `is_empty` en `cap`.

De SPSC-ring scheidt de status van producent en consument, waardoor elke werkprocess-PID een eigen ring kan gebruiken. De MPSC-ring gaat ervan uit dat producenten elkaar vertrouwen: als een producent crasht nadat hij `tail` heeft geclaimd maar voordat hij `slot.turn` heeft gepubliceerd, blijft de consument steken bij dit onvoltooide slot.

`ShmPagedSlab<T: ShmPlain>` alloceert slots binnen een vooraf gemapped, vast gebied en biedt `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` en `for_each_live`.

Als de closure van `update` panicert, wordt de slot hersteld naar de `TAG_LIVE`-status van vóór de update; de payload wordt niet gewijzigd en de oude handle blijft geldig. Al gealloceerde slots herstellen bitmapbits die door een vertraagde `free` onjuist zijn gewist.

Als de schrijver crasht tijdens `alloc` of `update`, blijft de betreffende slot permanent in schrijfstatus: `free`, `update` en `try_read_snapshot` falen er allemaal op, en de slot wordt niet opnieuw gealloceerd. De crashgrenzen aan de ringzijde staan in de module-documentatie van `src/shm_ring.rs`; deze passage behandelt de slab-zijde.

Slotstatussen worden gemarkeerd met `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` en `TAG_RETIRED`. Zodra de generatie `SHM_GEN_MAX` bereikt, wordt de slot permanent met pensioen gestuurd. `ShmHandle` verpakt het paginanummer, slotnummer en generatie, en biedt `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` en `from_u64`.

`ShmError` omvat `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` en `SlabFull`. `ShmSlabHdr` is de geëxporteerde slab-kopstructuur; de slotstructuur wordt niet naar buiten geëxporteerd.

## Details van de prestatie-evaluatie

${ ./bench/detail.md }
