# hio_queue

Låsefrie køer og delt-minnekomponenter mellom prosesser i hio-runtime. Den tilbyr begrensede ringkøer, overlevering med kapasitet 1, ubegrensede segmenterte køer samt ringkøer og sidestilte slab-områder på kartlagt delt minne. Vekkingssiden tilbyr tretilstandsflagg, topologisk bevisst backoff, adresseventing innenfor prosessen og futex- samt wait-on-address-drevne mekanismer mellom prosesser.

Køene selv bruker kun atomære operasjoner; parkering og vekking bruker plattformens systemkall, og på systemer uten primitiver for adresseventing tilbakestilles det til en bøtte-tabell med betingelsesvariabler innenfor prosessen. Ringkøer, enkle plasser og segmenterte køer innenfor prosessen samles alle i `RawQueue`-grensesnittet, slik at velgeren og ventelogikken ikke trenger å skille mellom konkrete køtyper.

## Ytelsesmålinger

${ ./bench.md }

## Kjerneegenskaper

- Isolering av hurtigbufferlinjer: `CachePad` justeres etter målarkitekturens hurtigbufferlinje (128 byte for x86_64、aarch64、arm64ec og powerpc64), og produsent- og forbrukermarkørene ligger på ulike linjer for å unngå falsk deling.
- Begrensede ringer: Plassarrayene i `SpscRing`、`MpscRing` og `MpmcRing` er lagt ut etter logisk kapasitet, billettnumrene hopper over ubrukte plasser i halen for hver runde, og produsenten leser ikke forbrukermarkøren i hurtigstien. `SpscRing` og `LazySpscRing` støtter satsvis innsetting og uthenting, mens `MpscRing` støtter satsvis uthenting. `LazySpscRing` allokerer ikke plassminne før første skriving.
- Overlevering via én plass: `OneSpsc` bruker én plass og et atomisk statusord, mens `OneMpsc` og `OneMpmc` bruker to plasser og billettnumre. Den logiske kapasiteten er fastsatt til 1, lagringen er innebygd, og det allokeres ikke minne på heapen.
- Segmenterte køer: `SpscSeg`, `MpscSeg` og `MpmcSeg` har ubegrenset kapasitet. Meldingene organiseres i blokker, ferdigleste blokker sendes til reservepoolen, og i stabil tilstand kalles allokatoren ikke gjentatte ganger.

  Hver plass i en blokk har status `WRITE`, `READ` eller `DESTROY`, og den siste leseren henter inn hele blokken.

  Produsenter bruker CAS til å reservere et billettnummer. Produsenten som reserverer den siste ledige plassen i blokken installerer neste blokk før å skrive verdien, slik at forbrukere ikke hopper over innhentede blokker når de leter etter neste blokk.

  Forbrukere i `MpscSeg` leser kun publiserte plasser; forbrukere i `MpmcSeg` reserverer først et billettnummer og venter deretter på at den tilhørende produsenten skriver verdien.

  Den ubegrensede MPMC-en har dessuten `MpmcShardSeg`, som deler køen etter produsenttråder: Hver bane er en uavhengig segmentert kø med sitt eget komplette innhentingsprotokollsett. Produsenter og forbrukere konkurrerer ikke lenger om samme billettnummerlinje, og forbrukere skanner kun de brukte banene via `used`-bitkartet.

  Banene installeres ved behov, og hver bane cacher kun et lite antall reserveblokker. Ubrukte baner allokerer ingen meldingsblokker.
- Vekkeflagg: `AwakeFlag` opprettholder de tre tilstandene `IDLE`、`NOTIFIED` og `AWAKE`. `mark_notified` returnerer direkte når målet allerede er våkent. Hvis den oppdager at en annens vekking fortsatt er underveis, venter den først til reservasjonen er avgjort. Ved tilbaketrekking reserverer den på nytt og utfører systemkallet. `reset_to_idle` returnerer vekkinger som konkurrerer med innsovingen, slik at ingen vekkinger går tapt.
- Samlet søvnport: `SleepGate` samler porttilstand, hurtigbufferlinjeutfylling og pardannelsen mellom `light_barrier` / `heavy_barrier` på ett sted, til felles bruk for velgere, kjøretidskjernen og UI-sløyfer. Tilstandene er `IDLE`、`ARMED`、`PENDING` og `SIGNALED`: Etter reservasjon stoppes den først i `PENDING`, `SIGNALED` settes først når vekkingen lykkes, og ved feil går den tilbake til `ARMED`. Den som ser en reservasjon underveis, venter derfor til den er avgjort i stedet for å behandle en ulevert vekking som et mottatt varsel. `AwakeFlag` trekker tilbake `NOTIFIED`-biten når vekking mislykkes, slik at nye forsøk ikke blokkeres av sin egen forrige markering.
- Engangsoverlevering: `oneshot` bruker én `fetch_or` for å publisere verdien og vekke mottakeren, slik at mottakeren kan hente den med én enkelt lesing. Asynkrone wakere lagres inline, gjentatt polling kloner dem ikke på nytt, og funksjonen støtter asynkron polling, blokkeringsfri mottak, avbryting på mottakersiden og lukking basert på `drop`.
- Backoff og parkering: `Backoff` og `BackoffCfg` følger et budsjett i to trinn for spinning og yielding. Standardverdiene velges etter arkitektur og antall tilgjengelige CPU-er, og `set_cfg` kan overstyre den globale konfigurasjonen. `park`-modulen tilbyr prosessinterne `wait`、`wait_timeout`、`wake_one` og `wake_all` samt `Doorbell`, som danner par med de asymmetriske barrierene.
- Rått køgrensesnitt: `RawQueue` samler innsetting, uthenting og spørringer etter lengde og kapasitet. `RawSelectQueue` bruker `try_select` til å hente et token og `read_token` til å flytte elementer. MPMC-implementasjonen reserverer plass i select-fasen.
- Layoutfingeravtrykket i delaminnehodet beregnes med lokal FNV-1a, og verken delte ringer eller slab-er bruker hash-bibliotek. `ihash` brukes bare til hurtigbufferen for ventetabellen for navngitte semaforer i Windows.
- Venting mellom prosesser: `OsSharedPark` implementerer `SharedPark` i [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS bruker `os_sync_wait_on_address`, mens Linux bruker `FUTEX_WAIT_BITSET` med en tidsfrister basert på monoton klokke. `ShmParkTable` og `ShmParkCtx` plasserer ventetellertabellen i en delt kartlegging og regner om forskyvninger ut fra kartleggingsbasen.
- Ringer og slab-er i delt minne: `ShmSpscRing` og `ShmMpscRing` representerer interne pekere som byteforskyvninger relativt til avbildningens basisadresse, slik at de kan kobles til på ulike virtuelle adresser i ulike prosesser. `ShmPagedSlab` bruker faste sider, bitmap-er og generasjons-seqlock til å tilby lesing av øyeblikksbilder.

## Styring av funksjoner

- `default`: Aktiverer både `std` og `shm`.
- `std`: Aktiverer samtidig `hio_trait/std`, `thiserror?/std`, `libc` og (kun for Windows-mål) `ihash`. Nye funksjoner inkluderer adresseventing og dørklokke innenfor prosessen (`park`, `Doorbell`, `OsSharedPark`), engangsoverlevering med `oneshot`, konvertering fra `ShmError` til `std::io::Error` samt backoff-konfigurasjon basert på antall CPU-er. Ventetabellen for navngitte semaforer på Windows bruker `ihash`.
- `shm`: Innfører `thiserror`. Nye elementer inkluderer `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` samt `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Aktiverer samtidig `std`. Nye funksjoner inkluderer trådlokal backoff og tellere for pågående lesinger (`spin_stat::Stats`, `take` og `record_*`), slik at måleverktøy kan tilordne venting til spesifikke tråder. Tellerne for velgeren ligger i `hio_chan::spin_stat`. Deaktiveres som standard; når den aktiveres, legger hvert backoff-trinn til et par ekstra instruksjoner.

Når `std` deaktiveres med `--no-default-features`, kompileres hele pakken med `#![no_std]` + `alloc`. Ringkøer, enkle plasser, segmenterte køer, `Backoff`, `AwakeFlag` samt `ShmParkTable`/`ShmParkCtx` er fortsatt tilgjengelige. Overgivelsesfasen i backoff reduseres til `core::hint::spin_loop()`, og sperrene bruker kun maskinvarebaserte `fence`. `park`, `Doorbell`, `OsSharedPark` og konverteringen til `std::io::Error` fjernes. Dersom `shm` også deaktiveres, fjernes dessuten ringkøer og slab-områder i delt minne, `ShmError` og avhengigheten til `thiserror`. Avhengighetstreet inneholder da verken `std`, `libc` eller `windows-sys`.

## Filstruktur

Kun implementasjonene som refereres eksternt via sti beholder `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`). De øvrige modulene er private, og alle offentlige elementer eksporteres flatt fra crate-roten.

- `src/lib.rs`: Modulerklæringer, funksjonsstyring og offentlige eksporter.
- `src/raw.rs`: `RawQueue`- og `RawSelectQueue`-traitene.
- `src/pad.rs`: `CachePad`, en wrapper justert etter hurtigbufferlinjen.
- `src/lap.rs`: Billettnummerberegning og plassavbildning for begrensede ringer.
- `src/heap.rs`: Reduserer mengden heap-innhenting under glibc for å unngå at hver frigjøring utløser en `malloc_trim`.
- `src/shm_util.rs`: Hjelpemidler for justering, layoutberegning og grensekontroll i det delte området.
- `src/spsc_ring.rs`: Begrenset SPSC-ring og variant med lat allokering.
- `src/mpsc_ring.rs`: Begrenset MPSC-ring.
- `src/mpmc_ring.rs`: Begrenset MPMC-ring.
- `src/turn_ring.rs`: Billettringen som deles mellom `MpscRing` og `MpmcRing`. Intern type, ikke eksportert.
- `src/seg_spare.rs`: Reservepoolen `SparePool` og blokkprotokollen `SpareBlock` for segmenterte køer. Interne typer.
- `src/one.rs`: SPSC-, MPSC- og MPMC-køer med kapasitet 1.
- `src/seg_spsc.rs`: Ubegrenset segmentert SPSC-kø.
- `src/seg_mpsc.rs`: Ubegrenset segmentert MPSC-kø med én billettnummerkjede og global FIFO på tvers av produsenter.
- `src/seg_shard.rs`: Banemekanismen som deles mellom MPSC- og MPMC-køer med separate baner: trådlokal bane-cache, latensinstallasjonstabell, konkurranse ved første installasjon, innhenting av reserveblokker, bitkartskanning og sletting (`std`-funksjon).
- `src/seg_mpsc_shard.rs`: En variant av den ubegrensede MPSC-en som deler køen etter produsenttråder. Hver bane er en uavhengig `MpscSeg`, med FIFO innenfor samme tråd og ukordnet rekkefølge mellom tråder (`std`-funksjon).
- `src/seg_mpmc.rs`: Ubegrenset segmentert MPMC-kø med én billettnummerkjede og global FIFO på tvers av produsenter.
- `src/seg_mpmc_shard.rs`: En variant av den ubegrensede MPMC-en som deler køen etter produsenttråder. Hver bane er en uavhengig `MpmcSeg`, og forbrukere skanner alle banene; FIFO innenfor samme tråd og ukordnet rekkefølge mellom tråder (`std`-funksjon).
- `src/awake.rs`: Vekkeflagg med tre tilstander.
- `src/sleep_gate.rs`: Søvnporten `SleepGate`, inkludert tilstanden `PENDING` for reservasjoner underveis.
- `src/oneshot.rs`: Engangsoverlevering av én verdi med `OneshotTx`、`OneshotRx` og `oneshot` (`std`-funksjonen).
- `src/backoff.rs`: Backoff med spinning og yielding.
- `src/park.rs`: Prosessintern adresseventing, vekking og dørklokke (`std`-funksjonen).
- `src/barrier.rs`: Minnesperre ved vekkegrenser, inndelt i fire grupper.
  - Asymmetrisk paring: `light_barrier`, `heavy_barrier` og `light_barrier_free`. Når Linux registrerer ekspediert `membarrier`, er det null maskinvarebarrierer i varmposten; Windows bruker `compiler_fence` i varmposten og `FlushProcessWriteBuffers` i kaldposten. `light_barrier_free` rapporterer om den lokale lette halvdel av barrieren er fri for maskinvarebarrierer, slik at kalleren kan velge mellom de to protokollene.
  - Symmetrisk SC: `sc_fence`, `sc_edge` og `sc_fence_after_rmw`.
  - Støtte for sondering etter RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8` og `sc_probe_u8`.
  - Parkeringsbarriere: `park_fence`.
- `src/park_shared.rs`: `SharedPark`-driver på tvers av prosesser (`std`-funksjonen) og en delt ventetabell som kan brukes uten `std`.
- `src/shm_ring.rs`: SPSC- og MPSC-ringer i delt minne (`shm`-funksjonen).
- `src/shm_slab.rs`: Sidestøttet slab i delt minne (`shm`-funksjonen).
- `src/spin_stat.rs`: Trådlokal avkling og tellere for inflight-lesting (funksjonaliteten `spin-stats`).
- `src/error.rs`: `ShmError` (`shm`-funksjonen).

## Bruk og grensesnitt

Ringkøer, enkeltspor- og segmentkøer innenfor en prosess implementerer alle `hio_queue::RawQueue`. Metodene for inn- og utskjøting er begge `unsafe`: Kalleren må sikre at hver kø bare har det tillatte antallet produsenter og forbrukere – én produsent og én forbruker for SPSC, flere produsenter og én forbruker for MPSC, og et vilkårlig antall for MPMC. `len`, `cap`, `is_empty` og `is_full` er bare-les-brikker som trygt kan deles. `MultiProducer` og `MultiConsumer` markerer køer som tillater henholdsvis flere produsenter eller forbrukere; overordnede kanaler bruker dette til å begrense kloning av koblingshåndtak. `LazySpscRing` implementerer bare `RawQueue`; de øvrige begrensede ringkøene, enkeltspor-køene og segmentkøene implementerer også `RawSelectQueue` for at velgeren skal kunne hente data i to trinn.

### Begrensede ringer

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Dette eksemplet er den eneste produsenten og forbrukeren.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

En fullstendig kjørbar versjon finnes i `examples/queue_basic.rs` (demonstrerer både enkeltspors overlevering og segmentkøer).

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)` og `MpmcRing::new(cap)` oppretter en kø med logisk kapasitet `cap`.

`SpscRing` og `LazySpscRing` tilbyr `unsafe push_batch` og `unsafe pop_batch`, mens `MpscRing` tilbyr `unsafe pop_batch` (kalleren må være den eneste forbrukeren). I SPSC flytter `unsafe pop_batch_mapped` forbrukerens markør selv om den tilknyttede lukken utløser en panic; allerede hentede spor leses ikke på nytt. Den tilknyttede lukken må ikke kalle tilbake til samme ring. `LazySpscRing` allokerer ikke sporarrayet før den første skrivingen, og `is_allocated` rapporterer denne tilstanden.

`MpscRing` og `MpmcRing` deler den interne billettringen `TurnRing`, som lokaliserer spor ut fra billettnummeret. Elementer publiseres med `Release`-spormerker sammen med asymmetriske barrierer (lett barriere for produsenten, tung barriere for den ventende siden), parret med velgerens sondering av tomme køer; forbrukersiden i `MpscRing` skriver bare til sin egen hurtigbuffer og utfører ikke CAS.

### Overlevering via én plass og segmenterte køer

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Dette eksemplet er den eneste produsenten og forbrukeren.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()` og `OneMpmc::new()` tar ikke imot kapasitet. Den logiske kapasiteten er fastsatt til 1, og tilstand og plass er innebygd i strukturen.

`SpscSeg::new()`, `MpscSeg::new()` og `MpmcSeg::new()` oppretter ubegrensede køer. `push` returnerer ikke feil, men er `unsafe` – kalleren må være den eneste produsenten; `try_pop` krever tilsvarende én eneste forbruker. `trim_spare` frigjør blokker fra reservepoolen og returnerer antallet.

### Vekking, backoff og parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: returnerer true når målet er våkent, uten behov for systemkall; hvis en vekking underveis ikke er avgjort, utfører den selv systemkallet
let already_awake = flag.mark_notified();
// Målsløyfe: publiserer IDLE og returnerer om det finnes en konkurrerende vekking
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

En fullstendig kjørbar versjon finnes i `examples/wake_backoff.rs`.

`new` i `AwakeFlag` returnerer tilstanden `AWAKE`. `set_awake` fjerner ventende varsler, og `reset_to_idle` publiserer `IDLE` før innsoving. `mark_notified` registrerer vekkingen og rapporterer om det denne gangen kreves et systemkall: Den returnerer sann når målet er våkent. Hvis bare `NOTIFIED`-biten er satt, betyr det at et systemkall fra en annen sender fortsatt er underveis. Den venter da først med avgrenset spinning og yielding til dette er avgjort. Hvis målet går over til `AWAKE`, anses vekkingen som levert. Hvis reservasjonen trekkes tilbake, reserverer den på nytt og returnerer usann, slik at kalleren utfører systemkallet.

`BackoffCfg::new(spin_limit, yield_limit)` angir budsjettet. `Backoff::new` bruker gjeldende global konfigurasjon, `with_cfg` bruker en eksplisitt konfigurasjon, `with_profile` tar imot spinn- og yield-dybder utledet fra `HardwareProfile`, og `for_selector_wait` brukes til blokkerende venting i velgere. `spin`、`snooze` og `yield_now` fører sekvensen videre, `is_done` rapporterer at budsjettet er oppbrukt, og `reset` starter på nytt. `set_cfg` overstyrer konfigurasjonen på prosessnivå, og `active_cfg` returnerer den aktive konfigurasjonen.

`wait`、`wait_timeout`、`wake_one` og `wake_all` i modulen `hio_queue::park` opererer på `AtomicU32`. `Doorbell` tilbyr `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` og `park_until`.

### Rått køgrensesnitt

`RawQueue` definerer `Item` og `IS_BOUNDED` og tilbyr følgende metoder:

- `unsafe try_push_ptr`: Flytter ett element fra en peker. Ved suksess overføres eierskapet til køen.
- `unsafe try_push` og `unsafe try_push_one`: Skyver inn verdien; ved feil returneres verdien. Kalleren må være en av køens tillatte produsenter. `try_push_one` sonderer bare én gang: Dersom ringen er full, feiler operasjonen umiddelbart uten å kjøre den blokkerende sendersiden sin spinn for å vente på ledig plass, slik at asynkron sending og `try_send` kan kontrollere retry-budsjettet selv.
- `unsafe try_pop` og `unsafe try_pop_final`: Henter et element; kalleren må være en av køens tillatte forbrukere, sistnevnte brukes til å kontrollere på nytt i ventings- og velgestier.
- `len`、`cap`、`is_empty`、`is_full`: Spør etter lengde og kapasitet. `cap` returnerer `None` for ubegrensede køer.

`RawSelectQueue` legger til `Token` og `CLAIM_ON_SELECT` og tilbyr:

- `unsafe try_select`: Prøver å velge neste lesbare element og returnerer en token; dersom `CLAIM_ON_SELECT` er true, reserveres sporet samtidig.
- `unsafe read_token`: Flytter elementet ut i henhold til tokenet.
- `unsafe drop_token`: Kaster et ulest token med reservert plass. Må kalles når `CLAIM_ON_SELECT` er true.

`CLAIM_ON_SELECT` er true for `MpmcRing`, `OneMpmc`, `MpmcSeg` og `MpmcShardSeg`; for øvrige implementasjoner er den false.

`CachePad<T>` justerer verdien til en cache-linjegrense. Den konstrueres med `CachePad::new`, og de offentlige feltene inneholder verdien direkte.

### Venting på tvers av prosesser

`OsSharedPark` implementerer `wait_u32`, `wake_one` og `wake_all` i `hio_trait::SharedPark`. macOS løser opp `os_sync_wait_on_address` med `dlsym`, Linux bruker `FUTEX_WAIT_BITSET` med tidsstempel fra en monoton klokke, og Miri bruker en prosessintern tabell. Andre systemer returnerer `Unsupported`. Den prosessinterne tabellen deler opp oppføringene i kroker basert på hashen av adressen. `wake_one` vekker hele kroken, og de øvrige ventende i krogen kontrollerer sine egne verdier før de eventuelt parkerer på nytt; sammenstøtende adresser mister derfor ikke vekkingen.

`ShmParkTable<BUCKET>` er en ventetellertabell plassert i starten av det delte området. Den inneholder `magic`, `region_hash` og `wait_cnt_li`, og `init_in_place(region_hash)` fullfører initialiseringen. I hvert krokeord plasseres den roterende epochen i de 16 øverste bitene og ventetellingen for den aktuelle epochen i de 16 nederste bitene. På Windows roteres 16 navngitte semaforer for prosessoverskridende venting basert på `epoch & 15`; ulike adresser innenfor samme krok kan ikke stjele hverandres vekking.

`ShmParkCtx::new(table, base_addr)` knytter ventetabellen til den aktuelle prosessens mappingsbaseadresse. `rel_offset` omregner atomære adresser til forskyvninger innenfor mappingen. På Windows inneholder denne konteksten håndtakene til de navngitte semaforene som er åpnet for prosessoverskridende venting; ved destruksjon av konteksten kalles `CloseHandle` for alle, og det finnes ikke lenger noen permanent prosessnivå-cache.

### Ringer og sidestøttede strukturer i delt minne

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

En fullstendig kjørbar versjon finnes i `examples/shm_ring.rs`.

Baseadressen for det delte området i `ShmSpscRing` og `ShmMpscRing` er justert til minst 128 byte, og `ShmRingHdr`, `ShmProducerLine` og `ShmConsumerLine` ligger ved forskyvningene 0, 128 og 256. Elementtypen for begge ringene krever `Copy`; `ShmPagedSlab` krever `ShmPlain`, det vil si en `Copy`-type uten padding og uten pekere der alle bitmønstre er gyldige. Skalarer og arrayer er allerede implementert. `usize` og `isize` brukes med samme ordlengde på begge sider; ved deling mellom arkitekturer må fastbredde-typer brukes i stedet.

Egendefinerte strukturer med `#[repr(C)]` kan selvimplementeres når feltene ikke har padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Feltene er tett pakket uten padding, og alle heltallsbitmønstre er gyldige.
unsafe impl ShmPlain for Row {}
```

Konstruksjon og tilknytning:

- `required_byte_len(cap)` returnerer det nøyaktige antallet byte.
- `init_in_slice` initialiserer innenfor en skrivbar slice.
- `unsafe init_raw` initialiserer på en rå avbildningspeker.
- `unsafe attach_raw` og `unsafe attach_shm` kobler til en allerede initialisert avbildning. `attach_shm` tar imot `hio_trait::ShmRegion`.

`ShmSpscRing` tilbyr `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full` og `cap`. `ShmMpscRing` tilbyr `try_push`、`try_pop`、`len`、`is_empty` og `cap`.

SPSC-ringen isolerer produsent- og forbrukertilstand og egner seg for én ring per arbeidsprosess-PID. MPSC-ringen forutsetter at produsentene stoler på hverandre: Hvis en produsent krasjer etter å ha reservert `tail`, men før `slot.turn` er publisert, stopper forbrukeren ved denne ufullstendige plassen.

`ShmPagedSlab<T: ShmPlain>` allokerer spor i et fast forhåndskartet område og tilbyr `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` og `for_each_live`.

Når lukken i `update` utløser en panic, gjenopprettes sporet til `TAG_LIVE`-tilstanden fra før oppdateringen. Innholdet er ikke endret, og det gamle håndtaket forblir gyldig. Allokerte spor retter opp bitmappeslag som en forsinket `free` utilsiktet har ryddet.

Hvis skriveren krasjer midt under `alloc` eller `update`, vil sporet forbli permanent i skrivetilstand: `free`, `update` og `try_read_snapshot` vil alle mislykkes på det, og sporet vil heller ikke bli allokert på nytt. Krasjgrensen på ringsiden er beskrevet i moduldokumentasjonen i `src/shm_ring.rs`; slab-siden er dette punktet.

Slotilstandene markeres med `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` og `TAG_RETIRED`; når generasjonen når `SHM_GEN_MAX`, pensjoneres den permanent. `ShmHandle` pakker sammen sidenummer, spornummer og generasjon, og tilbyr `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` og `from_u64`.

`ShmError` inneholder `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` og `SlabFull`. `ShmSlabHdr` er den eksporterte slab-hodestrukturen; slotstrukturen eksporteres ikke eksternt.

## Detaljer om ytelsesmålinger

${ ./bench/detail.md }
