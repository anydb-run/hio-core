# hio_queue

Låsfrie køar og delte minne mellom prosessar for hio-runtimet. Den tilbyr avgrensa ringar, overføring med kapasitet 1, ubegrensa segmenterte køar, samt ringar og sidestilte slab-område på kartlagt delt minne. Vekkingssida tilbyr eit tretilstandsflagg, topologisk medviten tilbakehald, adresseventing innanfor prosessen, og futex- og wait-on-address-drivne mekanismar mellom prosessar.

Køane sjølve nyttar berre atomære operasjonar; parkering og vekking går via systemkall for plattforma, og på system utan primitive for adresseventing går ein tilbake til ei tabell med betingingsvariablar innanfor prosessen. Ringar, éin-slot- og segmenterte køar innanfor prosessen fell alle saman på `RawQueue`-grensesnittet, slik at veljar- og ventelogikken ikkje treng skilje mellom spesifikke køtypar.

## Ytingstesting

${ ./bench.md }

## Kjenneteikn

- Kachelinjeisolasjon: `CachePad` er justert etter kachelinja til målarkitekturen (x86_64, aarch64, arm64ec og powerpc64 er 128 byte), slik at produsent- og forbrukarpeikaren ligg på ulike linjer og unngår falsk deling.
- Avgrensa ringar: Slotarraya i `SpscRing`, `MpscRing` og `MpmcRing` er organisert etter den logiske kapasiteten; nummersetjinga hoppar over ubrukte posisjonar i slutten av kvar runde, og produsenten les ikkje forbrukarpeikaren i hurtigvegen. `SpscRing` og `LazySpscRing` støttar batch-inn- og -utskifting, medan `MpscRing` støttar batch-utskifting; `LazySpscRing` allokerer ikkje minne til slott før den første skrivinga.
- Éin-slot-overføring: `OneSpsc` nyttar éin slot og eit atomært statusord, medan `OneMpsc` og `OneMpmc` nyttar to slot og nummersetjing; den logiske kapasiteten er fastsett til 1, lagra inline, utan allokering av heap-minne.
- Segmenterte køar: `SpscSeg`, `MpscSeg` og `MpmcSeg` har ubegrensa kapasitet; meldingane er organiserte i blokker, og blokker som er ferdig lesne, går over i ein reservepool, slik at allokatoren ikkje blir kalla om og om att i stabil drift.

  Kvar slot i ei blokk har statusane `WRITE`, `READ` og `DESTROY`; den siste lesaren hentar heile blokk tilbake.

  Produsentane nyttar CAS til å reservere nummersetjingar; produsenten som reserverer den siste ledige slotten i ei blokk, installerer neste blokk før han skriv verdien, slik at forbrukaren ikkje hoppar over allereie henta blokker når han leitar etter neste blokk.

  Forbrukarane i `MpscSeg` les berre publiserte slot; forbrukarane i `MpmcSeg` reserverer først nummersetjinga og ventar deretter på at den aktuelle produsenten skriv verdien.

  Den ubegrensa MPMC-varianten har òg `MpmcShardSeg`, som deler opp køen etter produsenttrådar: kvar bane er ei eiga segmentert kø med sitt eige resirkuleringsprotokollsett, slik at produsentar og forbrukarar ikkje lenger konkurrerer om same nummersetjing, og forbrukarane skannar berre dei baneane som er i bruk, ved hjelp av `used`-bitkartet.

  Banar blir installerte etter behov, og kvar bane cachear berre eit lite tal reserveblokker; ubrukte banar allokerer ingen meldingsblokker.
- Vekkingflagg: `AwakeFlag` held styr på dei tre tilstandane `IDLE`, `NOTIFIED` og `AWAKE`; `mark_notified` returnerer direkte dersom målet allereie er vekt, ventar på at reservasjonen til ei annan vekking blir stadfesta dersom han oppdagar at ei annan vekking framleis er under veg, og ved tilbaketrekking reserverer han på nytt og startar eit systemkall; `reset_to_idle` returnerer vekkingar som konkurrerer om å gå tilbake til inaktiv tilstand og unngå at vekkingar går tapt.
- Einingssoverport: `SleepGate` samlar porttilstand, kachelinjepolstring og paringa av `light_barrier` / `heavy_barrier` på éin stad, slik at veljaren, køyringskjernen og UI-sløyfa kan dele han. Tilstandane er `IDLE`, `ARMED`, `PENDING` og `SIGNALED`: etter reservasjon stoppar ein først i `PENDING`, erst til vekkinga lukkast blir tilstanden sett til `SIGNALED`, og ved feil går ein tilbake til `ARMED`, slik at den parten som ser at reservasjonen er under veg, ventar på at han blir stadfesta, i staden for å rekne ei ulevert vekking som ei varsling. `AwakeFlag` trekkjer tilbake `NOTIFIED`-biten når vekkinga mislykkast, slik at neste forsøk ikkje blir blokkert av merkinga frå den førre gongen.
- Ein-gong-overføring: `oneshot` nyttar éin `fetch_or` til å publisere verdien og vekte mottakaren, og mottakaren kan hente verdien med éin lesing; asynkrona waker blir lagrade inline, og gjenteken polling klonar dei ikkje på nytt. Støttar asynkron polling, blokkeringsfri mottaking, kansellering på mottakarsida og lukking basert på drop.
- Tilbakehald og parkering: `Backoff` og `BackoffCfg` går vidare etter eit totrinnsbudsjett med spinn og yielding; standardverdiane blir valde ut frå arkitektur og tal på tilgjengelege CPU-ar, og `set_cfg` kan overskrive den globale konfigurasjonen. `park`-modulen tilbyr `wait`, `wait_timeout`, `wake_one` og `wake_all` innanfor prosessen, i tillegg til `Doorbell` med paring av asymmetriske barrierar.
- Grunnkøegrensesnitt: `RawQueue` standardiserer inn- og utskifting, lengd- og kapasitetsspurningar; `RawSelectQueue` nyttar `try_select` til å hente ein token og `read_token` til å flytte element, og MPMC-implementeringa reserverer slotten i veljarfasen.
- Fingeravtrykket for oppsettet til hovudet i delt minne blir rekna med lokal FNV-1a; delte ringar og slab-område nyttar ikkje hashbibliotek. `ihash` blir berre brukt til å cache ventekartet for namngjevne semaforar på Windows.
- Venting mellom prosessar: `OsSharedPark` implementerer `SharedPark` frå [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS nyttar `os_sync_wait_on_address`, medan Linux nyttar `FUTEX_WAIT_BITSET` og ein monoton klokkesluttid. `ShmParkTable` og `ShmParkCtx` legg ventetalstabellen i den delte kartlegginga og omreknar forskyvingar ut frå kartleggingsbasen.
- Delte minneringar og slab-område: `ShmSpscRing` og `ShmMpscRing` representerer dei indre peikarane som byteforskyvingar relativt til kartleggingsbasen, slik at dei kan festast til ulike virtuelle adresser i ulike prosessar; `ShmPagedSlab` nyttar faste sider, eit bitkart og ein generasjonsbasert seqlock for å tilby snapshot-lesing.

## Funksjonsveljarar

- `default`: Aktiverer både `std` og `shm`.
- `std`: Aktiverer òg `hio_trait/std`, `thiserror?/std`, `libc` og (berre for Windows-mål) `ihash`. Legg til adresseventing og doorbell innanfor prosessen (`park`, `Doorbell`, `OsSharedPark`), ein-gong-overføring med `oneshot`, konvertering frå `ShmError` til `std::io::Error`, samt tilbakehaldskonfigurasjon som oppdagar talet på CPU-ar; ventekartet for namngjevne semaforar på Windows nyttar `ihash`.
- `shm`: Innførte `thiserror`. Nye `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` og `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Aktiverer òg `std`. Nye trådalige backoff- og inflight-leseteljarar (`spin_stat::Stats`, `take` og `record_*`), slik at måleverktøy kan tilskrive ventetid til trådar; selektorteljarar finn ein i `hio_chan::spin_stat`. Stengt som standard; når slått på, krev kvar backoff-steg eit par kommandar til.

Når `std` er stengt (`--no-default-features`) byggast heile crate-en med `#![no_std]` + `alloc`: prosesseinterne ringer, enkelslot-køar, segmenterte køar, `Backoff`, `AwakeFlag` og `ShmParkTable`/`ShmParkCtx` er framleis tilgjengelege, yield-fasen i backoff degenererer til `core::hint::spin_loop()`, sperringar går gjennom rein maskinvare `fence`; `park`, `Doorbell`, `OsSharedPark` og `std::io::Error`-konverteringar er fjerna. Når `shm` òg er stengt, vert felles-minne-ringar, felles-minne-slab, `ShmError` og `thiserror`-avhengigheit fjerna; då inneheld ikkje avhengjestruttura `std`, `libc` eller `windows-sys`.

## Filstruktur

Berre implementasjonar som eksternt blir refererte ved veg beheld `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); øvrig modul er private, offentlege objekt eksportert flatt frå crate-roten.

- `src/lib.rs`: moduldeklarasjonar, funksjonsportar og offentlege eksportar.
- `src/raw.rs`: `RawQueue` og `RawSelectQueue`-trekket.
- `src/pad.rs`: kasselinjejustert omslag `CachePad`.
- `src/lap.rs`: billett-aritmetikk og slottilordning for avgrensa ringer.
- `src/heap.rs`: glibc-haupthugstikk med partiforkorting, unngår `malloc_trim` ved kvar frigjeving.
- `src/shm_util.rs`: justering, layoututrekning og grensjeks-hjelpemiddel for felles område.
- `src/spsc_ring.rs`: avgrensa SPSC-ring og tresleg tilordning-variant.
- `src/mpsc_ring.rs`: avgrensa MPSC-ring.
- `src/mpmc_ring.rs`: avgrensa MPMC-ring.
- `src/turn_ring.rs`: billettring felles for `MpscRing` og `MpmcRing`, intern type, ikkje offentleg eksportert.
- `src/seg_spare.rs`: reserveblokkpool `SparePool` og blokkprotokoll `SpareBlock` for segmenterte køar, intern type.
- `src/one.rs`: SPSC-, MPSC- og MPMC-køar med kapasitet 1.
- `src/seg_spsc.rs`: ubunden SPSC-segmentert kø.
- `src/seg_mpsc.rs`: ubunden MPSC-segmentert kø, éin billett-kjede, global FIFO over produsentar.
- `src/seg_shard.rs`: lane-mekanisme felles for MPSC- og MPMC-kanal-køar: trådlane-kjarnemini, tresleg installasjonstabell, fyrste installasjonskonkurranse, reserveblokk-gjenvinning, bitmønster-skaning og nedtaking (`std`-funksjon).
- `src/seg_mpsc_shard.rs`: ubunden MPSC med per-produsentartråd-kanalvariant, kvar lane har ein eigen `MpscSeg`, FIFO i same tråd, uordna over trådar (`std`-funksjon).
- `src/seg_mpmc.rs`: ubunden MPMC-segmentert kø, éin billett-kjede, global FIFO over produsentar.
- `src/seg_mpmc_shard.rs`: ubunden MPMC med per-produsentartråd-kanalvariant, kvar lane har ein eigen `MpmcSeg`, forbrukarar skanerer alle lane; FIFO i same tråd, uordna over trådar (`std`-funksjon).
- `src/awake.rs`: trestats vaknarflagg.
- `src/sleep_gate.rs`: søvnport `SleepGate`, med inngåande kravstatus `PENDING`.
- `src/oneshot.rs`: éin-gangs overlevering av éin verdi `OneshotTx`, `OneshotRx` og `oneshot` (`std`-funksjon).
- `src/backoff.rs`: spinn- og yield-backoff.
- `src/park.rs`: prosesseinterne adresseparkering, vakning og dørkjel (`std`-funksjon).
- `src/barrier.rs`: minnesperringar ved vakningsgrenser, i fire grupper.
  - Asymmetriske par: `light_barrier`, `heavy_barrier`, `light_barrier_free`. På Linux gjev aksenert `membarrier`-registrering null maskinvarehegn i den varma vegen; Windows går via `compiler_fence` pluss kald-vegen `FlushProcessWriteBuffers`; `light_barrier_free` rapporterer om lokale lette halvdel krev maskinvarehegn, slik at tilkallaren kan velje mellom to protokollar.
  - Symmetrisk SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Skanhjelpemiddel etter RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkering-hegn: `park_fence`.
- `src/park_shared.rs`: mellomprosess `SharedPark`-drivar (`std`-funksjon) og felles ventetafalar tilgjengelege utan `std`.
- `src/shm_ring.rs`: felles-minne SPSC- og MPSC-ringar (`shm`-funksjon).
- `src/shm_slab.rs`: felles-minne sidde-slab (`shm`-funksjon).
- `src/spin_stat.rs`: trådalige backoff- og inflight-leseteljarar (`spin-stats`-funksjon).
- `src/error.rs`: `ShmError` (`shm`-funksjon).

## Bruk og grensesnitt

Innprosessringar, einslote køar og segmenterte køar implementerer alle `hio_queue::RawQueue`. Innpress- og uttaksmetodane for endepunkt er `unsafe`: kallarane må garantere at kvar kø berre har det tillete talet på produsentar og konsumentar – SPSC ein produserande og ein konsument, MPSC fleire produsentar og ein konsument, MPMC vilkårleg. `len`, `cap`, `is_empty` og `is_full` er berre-lescursorar, trygt å dele. `MultiProducer` og `MultiConsumer` markerer køar som tillèt fleire produsentar eller konsumentar; høgnivåkanalane grensar deretter kloning av endepunkthåndtak. `LazySpscRing` implementerer berre `RawQueue`; dei andre avgrensa ringar, einslote køar og segmenterte køar implementerer i tillegg `RawSelectQueue`, for at selektorar kan utføre todelt uttak.

### Avgrensa ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Dette dømet er den einaste produserande og konsumenten.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Fullt køyrbar versjon finst i `examples/queue_basic.rs` (demonstrerer òg einslot-øverlevering og segmenterte køar).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` skaper køar med logisk kapasitet `cap`.

`SpscRing` og `LazySpscRing` tilbyr `unsafe push_batch` og `unsafe pop_batch`, `MpscRing` tilbyr `unsafe pop_batch` (kallarane må vere den einaste konsumenten). SPSC sin `unsafe pop_batch_mapped` framskyt konsumentcursoren sjølv om mappinga paniker; allereie uttekne slot vert ikkje lese att; mappinga må ikkje kalle attende på same ringa. `LazySpscRing` allokerer ikkje slot-arrayet før første skrift; `is_allocated` rapporterer denne statusen.

`MpscRing` og `MpmcRing` deler den indre biljettringa `TurnRing`, posisjonerer slotar basert på biljettnummer, publiserer element med `Release`-slotstempel og brukar asymmetriske barrierer (lett barrier på produserande-sida, tyngre barrier på ventande-sida), parat med tom-kø-detektering frå selektoren; konsumentsida til `MpscRing` skriv berre i sin eigen cachepost, utan CAS.

### Einslot-øverlevering og segmenterte køar

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Dette dømet er den einaste produserande og konsumenten.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` tek ikkje imot kapasitet; logisk kapasitet er fastsett til 1, og tilstand og slot er innfelt i strukturen.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` skaper ubegrensde køar. `push` returnerer ikkje feil, men er `unsafe`; kallarane må vere den einaste produserande. `try_pop` krev òg ein einaste konsument. `trim_spare` frigjer blokkar i reservepula og returnerer talet.

### Vakking, tilbakegang og parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sendande: returnerer true når målet er vakka, ingen systemkall trengst; dersom ein pågåande vaking ikkje er avgjord, sender sjølv systemkall
let already_awake = flag.mark_notified();
// Målslekk: publiserer IDLE, returnerer om det finst ein konkurrerande vaking
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Fullt køyrbar versjon finst i `examples/wake_backoff.rs`.

`new` i `AwakeFlag` returnerer `AWAKE`-tilstand; `set_awake` ryddar ventande notifikasjonar, `reset_to_idle` publiserer `IDLE` før sovn. `mark_notified` registrerer vakking og rapporterer om systemkall er nødvendig denne gongen: returnerer sann når målet er vakt; berre `NOTIFIED`-biten tyder at eit anna sendande sin kall er pågåande – først avgrensa spinn for å vente på at det avgjerst, om målet skiftar til `AWAKE` blir det rekna som levert, om kravet trekkjest attende blir det tatt att og returnerer usann, og kallarane sender systemkall.

`BackoffCfg::new(spin_limit, yield_limit)` spesifiserer budsjett; `Backoff::new` brukar gjeldande global konfig, `with_cfg` brukar eksplisitt konfig, `with_profile` tek imot spinn- og overleveringsdjupe utleitt frå `HardwareProfile`, `for_selector_wait` brukast for selektors blokkerande venting. `spin`, `snooze`, `yield_now` framskyt sekvensen, `is_done` rapporterar at budsjettet er tomt, `reset` startar på nytt. `set_cfg` overskriv prosessnivåkonfig, `active_cfg` returnerer gjeldande konfig.

`wait`, `wait_timeout`, `wake_one`, `wake_all` i `hio_queue::park`-modulen opererer på `AtomicU32`. `Doorbell` tilbyr `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` og `park_until`.

### Rå kø-interface

`RawQueue` definerer `Item` og `IS_BOUNDED`, og tilbyr følgjande metoder:

- `unsafe try_push_ptr`: flyttar ein element frå peikar; ved suksess overlever eigedommen til køa.
- `unsafe try_push`, `unsafe try_push_one`: pressar inn verdiar; ved feil returnerer opphavleg verdi; kallarane må vere ein produserande som køa tillèt. `try_push_one` prøver berre éin gong: full ring feilar umiddelbart, køyrer ikkje blokkerande-sendinga sin full-ring-nåde spinn, til åsynleg sending og `try_send` som sjølve styrer retry-budsjett.
- `unsafe try_pop`, `unsafe try_pop_final`: tek ut element; kallarane må vere ein konsument som køa tillèt, sistnemnde for vent- og selekkjearbane for gjenkontroll.
- `len`, `cap`, `is_empty`, `is_full`: spørjar lengd og kapasitet; ubegrensde køar sin `cap` returnerer `None`.

`RawSelectQueue` legg til `Token` og `CLAIM_ON_SELECT`, og tilbyr:

- `unsafe try_select`: prøver å velje neste lesbart element og returnerer token; når `CLAIM_ON_SELECT` er sann, tar òg slot.
- `unsafe read_token`: tek ut element basert på token.
- `unsafe drop_token`：forkaste ulesne slot-token；må kallast når `CLAIM_ON_SELECT` er sann.

`CLAIM_ON_SELECT` er sann for `MpmcRing`, `OneMpmc`, `MpmcSeg` og `MpmcShardSeg`, medan dei andre implementasjonane er falsk.

`CachePad<T>` auerer verdien til kachelradstorleik, `CachePad::new` konstruerer, offentlege felt bær den indre verdien direkte.

### Tverrprosess-vent

`OsSharedPark` implementerer `wait_u32`, `wake_one` og `wake_all` frå `hio_trait::SharedPark`. macOS løyser `os_sync_wait_on_address` via `dlsym`, Linux brukar `FUTEX_WAIT_BITSET` og monotone klokke-deadlines, Miri brukar ein intern prosess-tabell; andre system gjev `Unsupported`. Den interne prosess-tabellen delast i burkar basert på haing av adresse, `wake_one` vekjar heile burka, dei andre ventande i burka kontrollerer att sine verdiar før dei parkerer på nytt, ved konflikterande adressar går vekkingar ikkje tapt.

`ShmParkTable<BUCKET>` er ein ventetaljering i hovudet på det delte området, inneheld `magic`, `region_hash` og `wait_cnt_li`, `init_in_place(region_hash)` fullfører initiering. I kvar burk legg den roterande epoch i dei høgste 16 bitene, medan venteteljinga for gjeldande epoch legg i dei lågaste 16 bitene. Tverrprosess-vent på Windows bruker 16 namnte semaphore i rotasjon etter `epoch & 15`, ulike adressar i same burk stjel ikkje vekkingar av kvarandre.

`ShmParkCtx::new(table, base_addr)` bind ventetabellen til mapping-baseadressa for gjeldande prosess, `rel_offset` reknar om den atomare adressa til ein forskyving i mappinga. På Windows held konteksten dei namnte semaphore-handler som er opna for tverrprosess-vent, og dei blir samlande lukka med `CloseHandle` ved dekonstruksjon, utan permanent prosess-nivå-kach.

### Delt minne og paginert struktur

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

Den komplette køyrbare versjonen finst i `examples/shm_ring.rs`.

`ShmSpscRing` og `ShmMpscRing`: det delte området har ein baseadresse justert til minst 128 byte, `ShmRingHdr`, `ShmProducerLine` og `ShmConsumerLine` ligg på forskyving 0, 128 og 256. Elementtypen for begge ringar krev `Copy`; `ShmPagedSlab` krev `ShmPlain`, det vil sei `Copy`-typer utan padding, utan peiarar og der alle bitmønster er gyldige, skalarer og arrayer er implementerte. `usize` og `isize` brukast med same ordbreidde på begge sider, ved deling tverrarkitektur må fast breidd-typer brukast.

Eiga definerte `#[repr(C)]`-struktar kan implementerast sjølv når felt ikkje har padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Felta er tett oppretta utan padding, alle heiltals bitmønster er gyldige.
unsafe impl ShmPlain for Row {}
```

Konstruksjon og tilkobling:

- `required_byte_len(cap)` gjev presist byteantal.
- `init_in_slice` initierer i ein skrivbar slice.
- `unsafe init_raw` initierer på ein rå mapping-peiar.
- `unsafe attach_raw` og `unsafe attach_shm` koplar til ein initialisert mapping; `attach_shm` mottar `hio_trait::ShmRegion`.

`ShmSpscRing` tilbyr `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` tilbyr `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC-ringar isolerer produserande og forbrukande tilstand, egna for ein ring per arbeidsprosess-PID. MPSC-ringar føreset at produserande har gjensidig litar: når ein produserande krasjar etter at `tail` er tilskriven, men før `slot.turn` er publisert, vil forbrukaren halde i den ufullferdige plassen.

`ShmPagedSlab<T: ShmPlain>` allokerer plassen i eit fast for-hands mappede område, og tilbyr `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` og `for_each_live`.

Når stengslinga til `update` panikerer, gjenopprettast plassen til `TAG_LIVE`-tilstanda frå før oppdateringa, lasten er ikkje endra, og gamle handler gjeld framleis. Allereie allokerer plassen rettiggjer bitar i bitmapen som ein sein `free` feilaktig rydda.

Dersom skriversida krasjar i midten av `alloc` eller `update`, vil plassen halde i skrivetilstanda for alltid: `free`, `update` og `try_read_snapshot` feilar alle for han, og plassen blir ikkje allokerer igjen. Krasjegrensa for ring-sida står i modullad i `src/shm_ring.rs`, slab-sida er denne teksten.

Plass-tilstand merkast med `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, generasjon over `SHM_GEN_MAX` blir permanent avskriven. `ShmHandle` pakkar sidetals, plassetals og generasjon, og tilbyr `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` og `from_u64`.

`ShmError` inneheld `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` og `SlabFull`. `ShmSlabHdr` er den eksporterte slab-hovudstruktur; plass-strukturen er ikkje eksportert utover.

## Detaljar for ytelsesmåling

${ ./bench/detail.md }
