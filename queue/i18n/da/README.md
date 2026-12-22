# hio_queue

hio-kernedrivets låsfrifri køer og komponenter til delt hukommelse tværs procesgrænser. Den tilbyder afgrænsede ringe, kapacitet-1-overgange, uafgrænsede segmenterede køer samt ringe og pagineret slab på delte hukommelseskortlægninger. Vågnings-siden tilbyder tretilstandsflag, topologibevidst backoff, procesintern adresseventning samt tværproces futex- og wait-on-address-drivere.

Køerne selv bruger udelukkende atomare operationer; parkering og vågnelse foregår via platformssystemkald, med tilbagefald til procesinterne betingelsesvariable bucket-tabeller på systemer uden adresseventningsprimitiver. De procesinterne ringe, enkeltslotter og segmenterede køer samles i `RawQueue`-grænsefladen, så selekterings- og ventelogik ikke behøver at skelne mellem konkrete køetyper.

## Præstationsvurderinger

${ ./bench.md }

## Kerneegenskaber

- Cache-linjisolering: `CachePad` justerer efter målarkitekturens cache-linjstørrelse (x86_64, aarch64, arm64ec, powerpc64 = 128 byte), producenter- og forbrugerpeglene ligger på hver sin linje, hvilket undgår falsk deling.
- Afgrænsede ringe: Slot-arrays i `SpscRing`, `MpscRing` og `MpmcRing` er udlagt efter logisk kapacitet; ticketnumre springer ugenyttede halepositioner over hver runde, og producenter læser ikke forbrugerpeglene i den hurtige sti. `SpscRing` og `LazySpscRing` understøtter batch-pusk og batch-pop, `MpscRing` understøtter batch-pop; `LazySpscRing` allokerer ikke slottukommelse før første skrivning.
- Enkeltslot-overgang: `OneSpsc` bruger ét slot og et atomar tilstandsord, `OneMpsc` og `OneMpmc` bruger to slots og ticketnumre; logisk kapacitet er fastsat til 1, opbevaring er inline, ingen stakallokering.
- Segmenterede køer: Kapaciteten for `SpscSeg`, `MpscSeg` og `MpmcSeg` er uafgrænset; beskeder organiseres i blokke, udlæste blokke sendes til reservetanken, og allokatoren kaldes ikke gentagne gange i stabil drift.

  Hvert slot i en blok bærer tilstandene `WRITE`, `READ`, `DESTROY`; den sidste læser rekvirerer hele blokken.

  Producenter kræver ticketnumre med CAS; den producer, der kræver det sidste tilgængelige slot i en blok, installerer efterfølgende blok før værdien skrives, så forbrugerne ikke springer rekvirerede blokke over ved søgning efter efterfølgende blok.

  Forbrugerne i `MpscSeg` læser kun publicerede slots; forbrugerne i `MpmcSeg` kræver først ticketnumre og venter derefter på, at den tilsvarende producer skriver værdien.

  Uafgrænset MPMC har desuden `MpmcShardSeg` med baner pr. producertråd: hver bane er en uafhængig segmenteret kø, der hver især bevarer hele rekvireringsprotokollen; producenter og forbrugere strider ikke længere om samme ticketlinje, og forbrugerne scanner kun brugte baner baseret på `used`-bitmønstret.

  Baner installeres efter behov, hver cacher kun et fåtal af reserveclokke; ubrugte baner allokere ikke beskedblokke.
- Vågningsflag: `AwakeFlag` vedligeholder de tre tilstande `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` returnerer direkte, hvis målet er vågent, venter på at et andres i-gang-vågningskrav fastsættes, trækker sig tilbage og genkræver derefter udfører systemkaldet; `reset_to_idle` returnerer vågnelsen, der konkurrerer med sove, for at undgå tabte vågnelser.
- Enkel søvnportal: `SleepGate` samler portaltilstand, cache-linjedækning og `light_barrier`/`heavy_barrier`-par ét sted, til fælles brug af selekter, kerneruntime og UI-loop. Tilstandene er `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: efter krav stoppes først i `PENDING`, sættes `SIGNALED` kun ved vellykket vågnelse, ved fejl falder tilbage til `ARMED`, så den part der ser et i-gang-krav venter på, det fastsættes, i stedet for at behandle en uleveret vågnelse som noteret. `AwakeFlag` trækker `NOTIFIED`-bitet tilbage ved vågningsfejl, så genforsøg ikke blokeres af sin egen tidligere markering.
- Éngangs-overgang: `oneshot` publicerer værdi og vågnelse med én `fetch_or`; modtageren henter den med ét enkelt læs. Asynkron waker opbevares inline, gentaget polling kloner ikke gentagne gange; understøtter asynkron polling, ikke-blokerende modtagelse, modtagerside-annullering og drop-baseret lukning.
- Backoff og parkering: `Backoff` og `BackoffCfg` fremskrider i to-trins budget for spinding og uddelegering; standardværdier vælges efter arkitektur og tilgængeligt CPU-antal, `set_cfg` kan overskrive den globale konfiguration. `park`-modulen tilbyder procesintern `wait`, `wait_timeout`, `wake_one`, `wake_all` samt `Doorbell` med parrede asymmetriske barrierer.
- Rå køgrænseflade: `RawQueue` samler pusk, pop, længde- og kapacitetsspørgsmål; `RawSelectQueue` bruger `try_select` til at hente token og `read_token` til at flytte elementer; MPMC-implementationen reserverer slots i select-fasen.
- Layoutfingerprint for delte hukommelse-headers beregnes med lokal FNV-1a; delte ringe og slab bruger ikke hash-bibliotek; `ihash` bruges udelukkende til cache af ventetabel for Windows-nemnedte semaphorer.
- Tværprocesventning: `OsSharedPark` implementerer `SharedPark` fra [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS bruger `os_sync_wait_on_address`, Linux bruger `FUTEX_WAIT_BITSET` med monoton urdeadline. `ShmParkTable` og `ShmParkCtx` placerer ventetalstabellen i delte kortlægninger og konverterer forskydninger baseret på kortlægningens basisadresse.
- Delte hukommelseringe og slab: `ShmSpscRing` og `ShmMpscRing` repræsenterer interne pointer som byte-forskydninger relativt til kortlægningens basisadresse og kan fastsættes ved forskellige virtuelle adresser i forskellige processer; `ShmPagedSlab` tilbyder snapshot-læsning med faste sider, bitmønstre og generationseqlocks.

## Funksionsgates

- `default`: aktiverer både `std` og `shm`.
- `std`: aktiverer `hio_trait/std`, `thiserror?/std`, `libc` og (kun Windows-mål) `ihash`. Tilføjer procesintern adresseventning og dørklokke (`park`, `Doorbell`, `OsSharedPark`), `oneshot`-éngangs-overgang, konvertering af `ShmError` til `std::io::Error` samt backoff-konfigurationsdetektion baseret på CPU-antal; Windows' ventetabel for nemnedte semaphorer bruger `ihash`.
- `shm`: Introduces `thiserror`. Adds `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` and `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Enables `std` as well. Adds thread-local backoff and inflight read counters (`spin_stat::Stats`, `take` and `record_*`), allowing measurement tools to attribute waiting to threads; selector counters are located in `hio_chan::spin_stat`. Disabled by default; when enabled, each backoff step adds a few extra instructions.

When `std` is disabled (`--no-default-features`), the entire crate compiles with `#![no_std]` + `alloc`: in-process rings, single-slot queues, segmented queues, `Backoff`, `AwakeFlag` and `ShmParkTable`/`ShmParkCtx` remain available; the yield phase of backoff degenerates to `core::hint::spin_loop()`, and barriers use pure hardware `fence`; `park`, `Doorbell`, `OsSharedPark` and `std::io::Error` conversion are removed. Disabling `shm` additionally removes shared-memory rings, shared-memory slab, `ShmError` and the `thiserror` dependency, at which point the dependency tree contains no `std`, `libc` or `windows-sys`.

## Filstruktur

Only implementations referenced externally by path retain `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); all other modules are private, and public items are exported flatly from the crate root.

- `src/lib.rs`: Module declarations, feature gates and public exports.
- `src/raw.rs`: `RawQueue` and `RawSelectQueue` traits.
- `src/pad.rs`: Cache-line-aligned wrapper `CachePad`.
- `src/lap.rs`: Ticket arithmetic and slot mapping for bounded rings.
- `src/heap.rs`: Batched heap reclamation under glibc, avoiding a `malloc_trim` call on every free.
- `src/shm_util.rs`: Alignment, layout calculation and bounds-checking utilities for shared regions.
- `src/spsc_ring.rs`: Bounded SPSC ring and lazy-allocation variant.
- `src/mpsc_ring.rs`: Bounded MPSC ring.
- `src/mpmc_ring.rs`: Bounded MPMC ring.
- `src/turn_ring.rs`: Ticket ring shared by `MpscRing` and `MpmcRing`; internal type, not exported publicly.
- `src/seg_spare.rs`: Spare block pool `SparePool` and block protocol `SpareBlock` for segmented queues; internal types.
- `src/one.rs`: SPSC, MPSC and MPMC queues with capacity 1.
- `src/seg_spsc.rs`: Unbounded SPSC segmented queue.
- `src/seg_mpsc.rs`: Unbounded MPSC segmented queue with a single ticket chain, providing global FIFO across producers.
- `src/seg_shard.rs`: Lane mechanism shared by sharded MPSC and MPMC queues: thread lane cache, lazy-install table, first-install race, spare block reclamation, bitmap scanning and teardown (`std` feature).
- `src/seg_mpsc_shard.rs`: Per-producer-thread sharded variant of unbounded MPSC; each lane has an independent `MpscSeg`, FIFO within the same thread, unordered across threads (`std` feature).
- `src/seg_mpmc.rs`: Unbounded MPMC segmented queue with a single ticket chain, providing global FIFO across producers.
- `src/seg_mpmc_shard.rs`: Per-producer-thread sharded variant of unbounded MPMC; each lane has an independent `MpmcSeg`, consumers scan all lanes; FIFO within the same thread, unordered across threads (`std` feature).
- `src/awake.rs`: Three-state wakeup flag.
- `src/sleep_gate.rs`: Sleep gate `SleepGate`, including in-flight pending state `PENDING`.
- `src/oneshot.rs`: One-shot single-value handoff `OneshotTx`, `OneshotRx` and `oneshot` (`std` feature).
- `src/backoff.rs`: Spin and yield backoff.
- `src/park.rs`: In-process address waiting, wakeup and doorbell (`std` feature).
- `src/barrier.rs`: Memory barriers at wakeup boundaries, divided into four groups.
  - Asymmetric pairs: `light_barrier`, `heavy_barrier`, `light_barrier_free`. On Linux, registering expedited `membarrier` means zero hardware fences on the hot path; on Windows, `compiler_fence` is used with cold-path `FlushProcessWriteBuffers`; `light_barrier_free` reports whether the local light half is fence-free, allowing callers to choose between the two protocols.
  - Symmetric SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Probe helpers after RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parking fence: `park_fence`.
- `src/park_shared.rs`: Cross-process `SharedPark` driver (`std` feature) and shared wait table available without `std`.
- `src/shm_ring.rs`: Shared-memory SPSC and MPSC rings (`shm` feature).
- `src/shm_slab.rs`: Shared-memory paged slab (`shm` feature).
- `src/spin_stat.rs`: Thread-local backoff and inflight read counters (`spin-stats` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## Brug og grænseflader

Procesinterne ringe, én-slot-køer og segmenterede køer implementerer alle `hio_queue::RawQueue`. Endepunktets push- og pop-metoder er `unsafe`: kalleren skal sikre, at hver kø kun har det tilladte antal producenter og forbrugere – SPSC: én producer og én forbruger, MPSC: flere producenter og én forbruger, MPMC: vilkårligt. `len`, `cap`, `is_empty` og `is_full` er readbare markører, der kan deles sikkert. `MultiProducer` og `MultiConsumer` markerer køer, der tillader flere producenter eller forbrugere; højniveaukanaler begrænser på baggrund heraf kloneringen af endepunktsstammer. `LazySpscRing` implementerer kun `RawQueue`; de øvrige begrænsede ringe, én-slot-køer og segmenterede køer implementerer desuden `RawSelectQueue`, så selekteringen kan udføre to-faset hentning.

### Begrænsede ringe

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Dette eksempel er den eneste producer og forbruger.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Den fulde kørbare version findes i `examples/queue_basic.rs` (demonstrerer også én-slot-overdragelse og segmenterede køer).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` og `MpmcRing::new(cap)` opretter en kø med logisk kapacitet `cap`.

`SpscRing` og `LazySpscRing` tilbyder `unsafe push_batch` og `unsafe pop_batch`; `MpscRing` tilbyder `unsafe pop_batch` (kalleren skal være den eneste forbruger). SPSC's `unsafe pop_batch_mapped` fremrykker forbrugermarkøren selv, når mappings-closuren paniker; allerede hentede slots læses ikke igen; mappings-closuren må ikke kalde tilbage til samme ring. `LazySpscRing` allokterer ikke slots-arrayet før første skrivning; `is_allocated` rapporterer tilstanden.

`MpscRing` og `MpmcRing` deler den interne ticket-ring `TurnRing`, der placerer slots efter ticketnummer, udgiver elementer med et `Release`-slotstempel og asymmetriske barriarer (let barriere på producer-siden, tung barriere på forbruger-siden), som parres med selekterings tom-kø-detektering; `MpscRing`'s forbruger-side skriver kun i sit eget cache-ord og udfører ingen CAS.

### Én-slot-overdragelse og segmenterede køer

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Dette eksempel er den eneste producer og forbruger.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` og `OneMpmc::new()` modtager ikke kapacitet; den logiske kapacitet er fastsat til 1, og tilstand samt slot indbygges i strukturen.

`SpscSeg::new()`, `MpscSeg::new()` og `MpmcSeg::new()` opretter ubegrænsede køer. `push` returnerer aldrig fejl, men er `unsafe`; kalleren skal være den eneste producer. `try_pop` kræver ligeledes den eneste forbruger. `trim_spare` frigiver blokke i reservepoolen og returnerer antallet.

### Opvågning, backoff og parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: returnerer true, hvis målet er vågent, uden systemkald; hvis en in-flight opvågning endnu ikke er sat, initieres systemkaldet af senderen selv
let already_awake = flag.mark_notified();
// Målløkke: udgiver IDLE og returnerer, om der er en konkurrerende opvågning
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Den fulde kørbare version findes i `examples/wake_backoff.rs`.

`AwakeFlag`'s `new` returnerer `AWAKE`-tilstand; `set_awake` rydder ventende notifikationer, og `reset_to_idle` udgiver `IDLE` før søvn. `mark_notified` registrerer opvågningen og rapporterer, om der denne gang kræves et systemkald: returnerer true, hvis målet er vågent; kun `NOTIFIED`-bit betyder, at en anden senders kald stadig er in-flight – der spinnes og yields med begrænsning, indtil det er sat; hvis målet skifter til `AWAKE`, betragtes det som leveret; hvis overtagelsen trækkes tilbage, gen-overtages den, og false returneres, så kalleren initierer systemkaldet.

`BackoffCfg::new(spin_limit, yield_limit)` angiver budgettet; `Backoff::new` bruger den aktuelle globale konfiguration, `with_cfg` bruger en eksplicit konfiguration, `with_profile` modtager spin- og yield-dybde udledt fra `HardwareProfile`, og `for_selector_wait` bruges til selekterings blokerende vent. `spin`, `snooze` og `yield_now` fremrykker sekvensen, `is_done` rapporterer udtømt budget, og `reset` genstarter. `set_cfg` overskrider den procesniveau konfiguration, og `active_cfg` returnerer den gældende konfiguration.

`hio_queue::park`-modulets `wait`, `wait_timeout`, `wake_one` og `wake_all` opererer på `AtomicU32`. `Doorbell` tilbyder `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` og `park_until`.

### Grundlæggende køinterface

`RawQueue` definerer `Item` og `IS_BOUNDED` og tilbyder følgende metoder:

- `unsafe try_push_ptr`: flytter et element fra en peger; ved succes overdrages ejendomsretten til køen.
- `unsafe try_push`, `unsafe try_push_one`: pusher pr. værdi; ved fejl returneres den oprindelige værdi; kalleren skal være en producer, som køen tillader. `try_push_one` udfører kun én probe: en fuld ring fejler med det samme uden at køre den blokerende grace-spin for en fuld ring, så async-sending og `try_send` selv kan styre genprøvebudgettet.
- `unsafe try_pop`, `unsafe try_pop_final`: popper et element; kalleren skal være en forbruger, som køen tillader; sidstnævnte bruges til genkontrol på vent- og selekteringsveje.
- `len`, `cap`, `is_empty` og `is_full`: forespørger længde og kapacitet; for ubegrænsede køer returneres `None` fra `cap`.

`RawSelectQueue` tilføjer `Token` og `CLAIM_ON_SELECT` og tilbyder:

- `unsafe try_select`: forsøger at udvælge det næste læsbare element og returnerer en token; når `CLAIM_ON_SELECT` er true, reserveres slotet samtidig.
- `unsafe read_token`: udtrækker elementet via token'en.
- `unsafe drop_token` kaster et ulæst slot-token væk; skal kaldes når `CLAIM_ON_SELECT` er true.

`CLAIM_ON_SELECT` er true for `MpmcRing`, `OneMpmc`, `MpmcSeg` og `MpmcShardSeg`, mens de øvrige implementeringer er false.

`CachePad<T>` justerer værdien til cache-linje, `CachePad::new` konstruerer, og det offentlige felt bærer den indre værdi direkte.

### Tværprocesvent

`OsSharedPark` implementerer `wait_u32`, `wake_one` og `wake_all` fra `hio_trait::SharedPark`. macOS resolverer `os_sync_wait_on_address` via `dlsym`, Linux bruger `FUTEX_WAIT_BITSET` med monoton ur deadline, Miri bruger en procesintern tabel; andre systemer returnerer `Unsupported`. Den procesinterne tabel fordeles i bucket efter adressehash, `wake_one` våger hele bucketen, andre ventere i bucketen genundersøger deres værdi og parkerer igen, så kolliderende adresser ikke mister opvågning.

`ShmParkTable<BUCKET>` er ventetæller-tabellen i det fælles regions header, indeholder `magic`, `region_hash` og `wait_cnt_li`, `init_in_place(region_hash)` gennemfører initialiseringen. Hver bucketens ord placerer den roterende æpoch i de høje 16 bits og ventetællingen for den aktuelle æpoch i de lave 16 bits. Windows' tværprocesvent roterer 16 navngivne semaphor efter `epoch & 15`, så forskellige adresser i samme bucket ikke stjæler opvågning fra hinanden.

`ShmParkCtx::new(table, base_addr)` binder ventetabelen til processets aktuelle mappingsbasisadresse, `rel_offset` konverterer atomar adresse til offset inden for mappingen. På Windows holder konteksten de navngivne semaphor-håndtag der er åbnet til tværprocesvent, de lukkes samlet via `CloseHandle` ved kontekstens destruktion, og der findes ingen procesniveau permanent cache længere.

### Fælles hukommelserringe og paginerede strukturer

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

Den fulde eksekverbare version findes i `examples/shm_ring.rs`.

`ShmSpscRing` og `ShmMpscRing` kræver at fælles regionens basisadresse er alignet på mindst 128 bytes, `ShmRingHdr`, `ShmProducerLine` og `ShmConsumerLine` ligger henholdsvis ved offset 0, 128, 256. Begge rings elementtype kræver `Copy`; `ShmPagedSlab` kræver `ShmPlain`, dvs. en `Copy`-type uden padding, uden peger, hvor alle bitmønstre er gyldige – skalarer og arrayer er implementeret. `usize` og `isize` bruges med samme ordstørrelse hos begge parter; ved tværarkitekturdeling skal der anvendes faste bredde-typer.

`#[repr(C)]` brugerdefinerede strukturer kan implementeres selv når felterne er uden padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Felterne er tæt arrangeret uden padding, alle heltalsbitmønstre er gyldige.
unsafe impl ShmPlain for Row {}
```

Konstruktion og vedhæftning:

- `required_byte_len(cap)` returnerer det præcise byteantal.
- `init_in_slice` initialiserer i et skrivbart slice.
- `unsafe init_raw` initialiserer på en rå mappingspeger.
- `unsafe attach_raw` og `unsafe attach_shm` vedhæfter på en initialiseret mapping; `attach_shm` modtager `hio_trait::ShmRegion`.

`ShmSpscRing` tilbyder `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` tilbyder `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC-ringe isolerer producer- og konsumenttilstand, hvilket er egnet til at hver worker-proces PID bruger en ring. MPSC-ringe forudsætter at producerne stiger i hinanden: hvis en producer crash'er efter at have reserveret `tail` men før `slot.turn` er publiceret, vil konsumenten stoppe ved den ufuldførte slot.

`ShmPagedSlab<T: ShmPlain>` allokterer slots i et fast forudmapperet område, og tilbyder `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` og `for_each_live`.

Når `update`s closure panic'er, gendannes slottet til `TAG_LIVE`-tilstanden før opdateringen, belægningen er ikke ændret, og den gamle håndter forbliver gyldig. Et allokeret slot reparerer bitmønstre der er fejlagtigt ryddet af en sen `free`.

Hvis skribenten crash'er midt i `alloc` eller `update`, vil slottet forblive permanent i skrive-tilstand: `free`, `update` og `try_read_snapshot` fejler alle for det, og slottet allokieres ikke igen. Rings krashgrænse er beskrevet i moduldokumentationen i `src/shm_ring.rs`, slabbens side er netop denne post.

Slottets tilstand markeres med `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, og når generationen når `SHM_GEN_MAX` pensioneres den permanent. `ShmHandle` pakker side-, slot- og generationsnummer, og tilbyder `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` og `from_u64`.

`ShmError` indeholder `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` og `SlabFull`. `ShmSlabHdr` er den eksporterede slab-headerstruktur; slot-structurerne eksporteres ikke eksternt.

## Ydelsesvurderingsdetaljer

${ ./bench/detail.md }
