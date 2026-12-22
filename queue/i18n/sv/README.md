# hio_queue

hio-komponenter för låsfria köer och delat minne mellan processer vid körning. De erbjuder begränsade ringar, överlämning med kapacitet 1, obegränsade segmenterade köer samt ringar och sidindelade slab-allokeringar på mappat delat minne. Uppvakningssidan tillhandahåller tre-tillståndsflaggor, topologimedveten backoff, adressväntan inom en process samt futex- och wait-on-address-drivrutiner mellan processer.

Köerna själva använder endast atomära operationer; parkering och uppvakning använder plattformens systemanrop, och på system utan primitiver för adressväntan faller de tillbaka till en tabell med villkorsvariabler inom processen. Ringar, enstaka platser och segmenterade köer inom en process mappas enhetligt till gränssnittet `RawQueue`, så att väljare och väntlogik inte behöver skilja på olika kötyper.

## Prestandautvärdering

${ ./bench.md }

## Huvudegenskaper

- Cache-radisolering: `CachePad` är justerad efter målarktitekturens cacheradstorlek (128 byte för x86_64, aarch64, arm64ec och powerpc64), så att producentens och konsumentens pekare hamnar på olika rader och undviker falsk delning.
- Begränsade ringar: `SpscRing`, `MpscRing` och `MpmcRing` arrangerar sina platser enligt den logiska kapaciteten; biljettnumret hoppar över oanvända platser i slutet av varje varv, och producenten läser inte konsumentens pekare i den snabba vägen. `SpscRing` och `LazySpscRing` stöder batch-in- och utskjutning, medan `MpscRing` stöder batch-utskjutning; `LazySpscRing` allokerar inte minne för platserna förrän första skrivningen sker.
- Överlämning med en enda plats: `OneSpsc` använder en enda plats och ett atomärt tillståndsord, medan `OneMpsc` och `OneMpmc` använder två platser och biljettnummer; den logiska kapaciteten är fast till 1, lagringen är inline och inget heap-minne allokeras.
- Segmenterade köer: `SpscSeg`, `MpscSeg` och `MpmcSeg` har obegränsad kapacitet. Meddelanden organiseras i block, och lästa block skickas till en reservpool, så att allokeraren inte anropas upprepade gånger i stabilt läge.

  Varje plats i ett block har statusen `WRITE`, `READ` eller `DESTROY`, och den sista läsaren återställer hela blocket.

  Producenter använder CAS för att reservera biljettnummer; den producent som reserverar den sista lediga platsen i ett block installerar nästa block innan värdet skrivs, så att konsumenten inte hoppar över ett redan återställt block när den letar efter nästa block.

  Konsumenter i `MpscSeg` läser endast publicerade platser; konsumenter i `MpmcSeg` reserverar först biljettnumret och väntar sedan på att motsvarande producent skriver värdet.

  Den obegränsade MPMC-versionen har även `MpmcShardSeg`, som delar upp data efter producenttrådar: varje körfält är en oberoende segmenterad kö med eget återställningsprotokoll. Producenter och konsumenter konkurrerar inte längre om samma biljettlinje, och konsumenter skannar endast de körfält som har använts, baserat på `used`-bitkartan.

  Körfält installeras vid behov, och varje körfält cachar endast ett fåtal reservblock; oanvända körfält allokerar inga meddelandeblock.
- Uppvakningsflaggor: `AwakeFlag` upprätthåller de tre tillstånden `IDLE`, `NOTIFIED` och `AWAKE`; `mark_notified` returnerar direkt om målet redan är väckt, väntar tills reserveringen slutförs om den upptäcker att någon annans uppvakning fortfarande pågår, och vid återkallning reserverar den på nytt och initierar ett systemanrop. `reset_to_idle` återställer den uppvakning som konkurrerar om att somna, för att undvika att förlora uppvakningar.
- Enhetlig sovdörr: `SleepGate` samlar dörrkontrolltillstånd, cache-radutfyllnad samt `light_barrier`/`heavy_barrier` på ett ställe, för gemensam användning av väljare, kärnan vid körning och UI-loopen. Tillstånden är `IDLE`, `ARMED`, `PENDING` och `SIGNALED`: efter reservation stannar den först i `PENDING`, sätts till `SIGNALED` först när uppvakningen lyckas, och återgår till `ARMED` vid misslyckande. Därför väntar den som ser en pågående reservation tills den slutförs, istället för att tolka en ej levererad uppvakning som redan meddelad. `AwakeFlag` återkallar `NOTIFIED`-biten vid misslyckad uppvakning, så att nästa försök inte blockeras av den föregående markeringen.
- Engångsöverlämning: `oneshot` publicerar värdet och väcker mottagaren med ett enda `fetch_or`, och mottagaren kan hämta värdet med en enda läsning. Asynkrona wakers lagras inline, och upprepad pollning klonar dem inte; den stöder asynkron pollning, icke-blockerande mottagning, avbrytning hos mottagaren samt stängning baserad på `drop`.
- Backoff och parkering: `Backoff` och `BackoffCfg` fortskrider enligt en tvåstegsbudget med spinning och processbyte. Standardvärdena väljs utifrån arkitektur och antal tillgängliga CPU:er, och `set_cfg` kan skriva över den globala konfigurationen. `park`-modulen tillhandahåller `wait`, `wait_timeout`, `wake_one` och `wake_all` inom en process, samt `Doorbell` med ett par asymmetriska barriärer.
- Gränssnitt för råa köer: `RawQueue` standardiserar in- och utskjutning samt fråga om längd och kapacitet; `RawSelectQueue` använder `try_select` för att hämta en token och `read_token` för att flytta element, och MPMC-implementationer reserverar en plats under select-steget.
- Layoutfingeravtrycket för delat minneshuvud beräknas med lokal FNV-1a; delade ringar och slab-allokeringar använder inget hashbibliotek. `ihash` används endast för att cacha vänttabellen för namngivna semaforer på Windows.
- Väntan mellan processer: `OsSharedPark` implementerar `SharedPark` från [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). macOS använder `os_sync_wait_on_address`, medan Linux använder `FUTEX_WAIT_BITSET` med en deadline från den monotona klockan. `ShmParkTable` och `ShmParkCtx` placerar vänträknetabellen i den delade mappningen och omräknar förskjutningar utifrån mappningens basadress.
- Delade minnesringar och slab-allokeringar: `ShmSpscRing` och `ShmMpscRing` representerar interna pekare som byteförskjutningar relativt mappningens basadress, vilket gör att de kan bifogas i olika virtuella adresser i olika processer. `ShmPagedSlab` erbjuder snapshot-läsning med fasta sidor, en bitkarta och en generationsbaserad seqlock.

## Funktioner som kan aktiveras

- `default`: aktiverar både `std` och `shm`.
- `std`: aktiverar även `hio_trait/std`, `thiserror?/std`, `libc` samt (endast för Windows-mål) `ihash`. Lägger till adressväntan och doorbell inom en process (`park`, `Doorbell`, `OsSharedPark`), engångsöverlämning med `oneshot`, konvertering från `ShmError` till `std::io::Error` samt backoff-konfiguration som detekterar antalet CPU:er. På Windows använder vänttabellen för namngivna semaforer `ihash`.
- `shm`: Införde `thiserror`. Nytt: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` samt `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Aktiverar även `std`. Nytt: trådspecifika backoff- och inflight-läsräknare (`spin_stat::Stats`, `take` samt `record_*`) så att mätverktyg kan attribueras väntetid till trådar; selektor-räknare finns i `hio_chan::spin_stat`. Avstängt som standard; när aktiverat tillägger det ett par instruktioner per backoffsteg.

När `std` är avstängt (`--no-default-features`) kompileras hela kretsen med `#![no_std]` + `alloc`: in-process-ringar, enkelslotsköer, segmenterade köer, `Backoff`, `AwakeFlag` samt `ShmParkTable`/`ShmParkCtx` är fortfarande tillgängliga, backoffens avystadium reduceras till `core::hint::spin_loop()`, och barriärer baseras på ren maskinvarlig `fence`; `park`, `Doorbell`, `OsSharedPark` samt konvertering till `std::io::Error` tas bort. När `shm` också avstängs tas delade minnesringar, delade minnesslabb, `ShmError` och `thiserror`-beroendet bort, varvid beroendeträdet inte innehåller `std`, `libc` eller `windows-sys`.

## Filstruktur

Endast implementationer som refereras externt via sökväg behåller `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); övriga moduler är privata, och publika objekt exporteras flatt från kretsens rot.

- `src/lib.rs`: Moduldekleringar, feature-flaggning och publika export.
- `src/raw.rs`: `RawQueue` och `RawSelectQueue`-trait.
- `src/pad.rs`: Cache-radjusterad wrapper `CachePad`.
- `src/lap.rs`: Ticketberäkning och slotmappning för begränsade ringar.
- `src/heap.rs`: Buntning av heap-frihets under glibc, undviker att varje frigörelse utlöser en `malloc_trim`.
- `src/shm_util.rs`: Hjälpfunktioner för justering, layoutberäkning och gränsvalidering i delade regioner.
- `src/spsc_ring.rs`: Begränsade SPSC-ringar och latsattningsvariant.
- `src/mpsc_ring.rs`: Begränsade MPSC-ringar.
- `src/mpmc_ring.rs`: Begränsade MPMC-ringar.
- `src/turn_ring.rs`: Ticket-ring delad mellan `MpscRing` och `MpmcRing`, intern typ, exporteras inte externt.
- `src/seg_spare.rs`: Reservblockspool `SparePool` och blockprotokoll `SpareBlock` för segmenterade köer, intern typ.
- `src/one.rs`: SPSC-, MPSC- och MPMC-köer med kapacitet 1.
- `src/seg_spsc.rs`: Obegränsade SPSC-segmenterade köer.
- `src/seg_mpsc.rs`: Obegränsade MPSC-segmenterade köer, enstaka ticketkedja, global FIFO över alla producenter.
- `src/seg_shard.rs`: Lane-mekanism som delas av MPSC- och MPMC-kö med banor: trådspecifikt lane-cache, lat installations-tabell, tvist vid första installation, återvinning av reservblock, bitmässkanering och förstöring (`std`-feature).
- `src/seg_mpsc_shard.rs`: Obegränsad MPSC med per-producenttrådlansvariant, en oberoende `MpscSeg` per lane; FIFO inom samma tråd, oordnad mellan trådar (`std`-feature).
- `src/seg_mpmc.rs`: Obegränsad MPMC-segmenterad kö, enstaka biljettkedja, global FIFO mellan producenter.
- `src/seg_mpmc_shard.rs`: Obegränsad MPMC med per-producenttrådlansvariant, en oberoende `MpmcSeg` per lane; konsumenter skannar alla banor; FIFO inom samma tråd, oordnad mellan trådar (`std`-feature).
- `src/awake.rs`: Trestatigt uppväckningsflagga.
- `src/sleep_gate.rs`: Sömngrind `SleepGate` med pågående ansökan `PENDING`.
- `src/oneshot.rs`: Engångs envärdesöverlämning `OneshotTx`, `OneshotRx` och `oneshot` (`std`-feature).
- `src/backoff.rs`: Spin och avståningsbackoff.
- `src/park.rs`: Inomprocess väntning, uppväckning och portknapp (`std`-feature).
- `src/barrier.rs`: Minnesbarriärer vid uppväckningsgräns, indelad i fyra grupper.
  - Asymmetrisk parning: `light_barrier`, `heavy_barrier`, `light_barrier_free`. När Linux registrerar expediterad `membarrier` används noll hårdvarubarriär på varmpass; Windows använder `compiler_fence` plus kallpass `FlushProcessWriteBuffers`; `light_barrier_free` rapporterar om den lokala lätta halvsektionen är fri från hårdvarubarriär, så att anroparen kan välja mellan de två protokollen.
  - Symmetrisk SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Provmätningstillstånd efter RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkeringsbarriär: `park_fence`.
- `src/park_shared.rs`: Mellanprocess `SharedPark`-drivrutin (`std`-feature) samt delad vänttabell utan `std`.
- `src/shm_ring.rs`: Delminnes SPSC- och MPSC-ring (`shm`-feature).
- `src/shm_slab.rs`: Delminnes sidbaserad slab (`shm`-feature).
- `src/spin_stat.rs`: Trådspecifik backoff och inflight-läsräknare (`spin-stats`-feature).
- `src/error.rs`: `ShmError` (`shm`-feature).

## Användning och gränssnitt

In-process ringar, enkelslot-köer och segmenterade köer implementerar alla `hio_queue::RawQueue`. Push- och pop-endpointmetoder är `unsafe`: anroparen måste garantera att varje kö endast har det tillåtna antalet producenter och konsumenter – SPSC en producent en konsument, MPSC flera producenter en konsument, MPMC godtyckligt. `len`, `cap`, `is_empty` och `is_full` är skrivskyddade pekarvärden som kan säkert delas. `MultiProducer` och `MultiConsumer` markerar köer som tillåter flera producenter eller konsumenter; högnivåkåer begränsar därefter kloning av endpoint-handtag. `LazySpscRing` implementerar endast `RawQueue`; övriga begränsade ringar, enkelslot-köer och segmenterade köer implementerar även `RawSelectQueue` för selektorns tvåstegs-hämtning.

### Begränsade ringar

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Detta exempel är den enda producenten och konsumenten.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Se den fullt körbara versionen i `examples/queue_basic.rs` (som även demonstrerar enkelslot-överlämning och segmenterade köer).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` och `MpmcRing::new(cap)` skapar en kö med logisk kapacitet `cap`.

`SpscRing` och `LazySpscRing` tillhandahåller `unsafe push_batch` och `unsafe pop_batch`; `MpscRing` tillhandahåller `unsafe pop_batch` (anroparen måste vara den enda konsumenten). SPSC: `unsafe pop_batch_mapped` avancerar konsumentens pekare även om mappningsclosen panikerar; slots som redan hämtats läses inte igen; mappningsclosen får inte återkalla samma ring. `LazySpscRing` allokerar inte slotsarrayen före den första skrivingen; `is_allocated` rapporterar detta tillstånd.

`MpscRing` och `MpmcRing` delar den interna ticketring `TurnRing`, placerar slots baserat på ticketnummer, publicerar element med `Release`-slotstämpel och asymmetriska barriärer (lätta barriärer för producenter, tunga på parkeringssidan), parat med selektorns tom kö-detektering; `MpscRing` konsumentänd skriver bara sitt eget cacheord, utan CAS.

### Enkelslot-överlämning och segmenterade köer

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Detta exempel är den enda producenten och konsumenten.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` och `OneMpmc::new()` tar inte emot kapacitet; logisk kapacitet är fixerad till 1, och tillstånd samt slot är inlinade i strukturen.

`SpscSeg::new()`, `MpscSeg::new()` och `MpmcSeg::new()` skapar obegränsade köer. `push` returnerar inte fel men är `unsafe`; anroparen måste vara den enda producenten. `try_pop` kräver på samma sätt den enda konsumenten. `trim_spare` frigör block i reservpoolen och returnerar antalet.

### Väckning, backoff och parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sändare: returnerar true om målet redan är vaknat, inget systemkall behövs; om en pågående väckning inte har landat initierar man själv ett systemkall
let already_awake = flag.mark_notified();
// Målcirkel: publicerar IDLE och returnerar om en konkurrerande väckning finns
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Se den fullt körbara versionen i `examples/wake_backoff.rs`.

`AwakeFlag` `new` returnerar `AWAKE`-status; `set_awake` rensar väntande notiser, `reset_to_idle` publicerar `IDLE` före insovning. `mark_notified` registrerar väckningen och rapporterar om ett systemkall behövs denna gång: returnerar true om målet är vakt; om endast `NOTIFIED`-biten är satt betyder det att en annan sändares kall fortfarande är på väg – börja med begränsad spinn-avstående väntan tills det landar, om målet övergår till `AWAKE` betraktas det som levererat, om anmärkningen dras tillbaka återanmäner man och returnerar false, då initierar anroparen systemkallet.

`BackoffCfg::new(spin_limit, yield_limit)` anger budget; `Backoff::new` använder aktuell global konfiguration, `with_cfg` använder explicit konfiguration, `with_profile` tar emot spinn- och avstångdjup härledd från `HardwareProfile`, `for_selector_wait` används för selektorns blockerande väntan. `spin`, `snooze`, `yield_now` avancerar sekvensen, `is_done` rapporterar att budgeten är uttömd, `reset` börjar om. `set_cfg` åsidosätter processnivå-konfiguration, `active_cfg` returnerar gällande konfiguration.

`hio_queue::park`-modulens `wait`, `wait_timeout`, `wake_one` och `wake_all` opererar på `AtomicU32`. `Doorbell` tillhandahåller `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` och `park_until`.

### Rå kögränssnitt

`RawQueue` definierar `Item` och `IS_BOUNDED` och tillhandahåller följande metoder:

- `unsafe try_push_ptr`: flyttar ett element från pekare, vid lyckad överföring går ägarskapet över till kön.
- `unsafe try_push`, `unsafe try_push_one`: trycker in per värde, vid fel returneras ursprungsvärdet; anroparen måste vara en producent som kön tillåter. `try_push_one` detekterar endast en gång: full ring misslyckas omedelbart, kör inte blockerande sändarens full-ring-nåd spinn, så att asynkron sändning och `try_send` själva kan styra upprepningsbudgeten.
- `unsafe try_pop`, `unsafe try_pop_final`: poppar element; anroparen måste vara en konsument som kön tillåter, senare används för omprövning längs vänt- och selekteringsvägar.
- `len`, `cap`, `is_empty`, `is_full`: frågar efter längd och kapacitet, obegränsade köers `cap` returnerar `None`.

`RawSelectQueue` lägger till `Token` och `CLAIM_ON_SELECT` och tillhandahåller:

- `unsafe try_select`: försöker välja nästa läsbara element och returnerar token; om `CLAIM_ON_SELECT` är true reserveras slot samtidigt.
- `unsafe read_token`: tar ut element baserat på token.
- `unsafe drop_token`: kasserar oavlästa token som upptar platser; måste anropas när `CLAIM_ON_SELECT` är true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` och `MpmcShardSeg` har `CLAIM_ON_SELECT` satt till true, medan övriga implementationer har det satt till false.

`CachePad<T>` justerar värdet efter cacheradstorlek, skapas med `CachePad::new`, och de publika fälten bär direkt det inre värdet.

### Väntan mellan processer

`OsSharedPark` implementerar `hio_trait::SharedPark`-metoderna `wait_u32`, `wake_one` och `wake_all`. macOS löser upp `os_sync_wait_on_address` via `dlsym`, Linux använder `FUTEX_WAIT_BITSET` med en tidsgräns från en monoton klocka, och Miri använder en processintern tabell; på andra system returneras `Unsupported`. Den processinterna tabellen delar upp poster i fack baserat på adresshash, `wake_one` väcker hela facket, varpå andra väntande parter i facket kontrollerar sina egna värden och stannar om, och adresskonflikter leder inte till att väckningar gårs vilse.

`ShmParkTable<BUCKET>` är en vänteräkningstabell placerad i början av det delade minnesområdet, innehållande `magic`, `region_hash` och `wait_cnt_li`; `init_in_place(region_hash)` slutför initialiseringen. För varje fack lagras den roterande epochen i de övre 16 bitarna och antalet väntande i den aktuella epochen i de nedre 16 bitarna. Väntan mellan processer på Windows roterar 16 namngivna semaforer enligt `epoch & 15`, och olika adresser inom samma fack kan inte stjäla varandras väckningar.

`ShmParkCtx::new(table, base_addr)` binder väntetabellen till den aktuella processens mappningsbasadress, och `rel_offset` omvandlar atomära adresser till förskjutningar inom mappningen. På Windows innehåller detta sammanhang handtag till de namngivna semaforer som öppnats för väntan mellan processer; vid sammanhangets destruktion anropas `CloseHandle` för alla, och det finns inte längre någon permanent processnivåcache.

### Delade minnesringar och sidstrukturer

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

En komplett körbar version finns i `examples/shm_ring.rs`.

Basadressen för det delade området i `ShmSpscRing` och `ShmMpscRing` måste vara justerad till minst 128 byte, medan `ShmRingHdr`, `ShmProducerLine` och `ShmConsumerLine` ligger vid förskjutningarna 0, 128 respektive 256. Elementtyperna för de två ringarna måste implementera `Copy`; `ShmPagedSlab` kräver `ShmPlain`, det vill säga en `Copy`-typ utan padding eller pekare där alla bitmönster är giltiga, och skalärer samt arrayer är redan implementerade. `usize` och `isize` används med samma ordbredd på båda sidor; vid delning mellan olika arkitekturer måste typer med fast bredd användas i stället.

Anpassade strukturer med `#[repr(C)]` kan implementeras manuellt så länge fälten inte har någon padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Fälten är tätt packade utan padding, och alla bitmönster för heltal är giltiga.
unsafe impl ShmPlain for Row {}
```

Skapande och anslutning:

- `required_byte_len(cap)` returnerar det exakta antalet byte som krävs.
- `init_in_slice` initierar inom en skrivbar slice.
- `unsafe init_raw` initierar vid en rå mappningspekare.
- `unsafe attach_raw` och `unsafe attach_shm` ansluter till en redan initierad mappning; `attach_shm` tar emot en `hio_trait::ShmRegion`.

`ShmSpscRing` tillhandahåller `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` och `cap`. `ShmMpscRing` tillhandahåller `try_push`, `try_pop`, `len`, `is_empty` och `cap`.

En SPSC-ring separerar producentens och konsumentens tillstånd och lämpar sig för att varje arbetsprocess baserat på sitt PID använder en egen ring. En MPSC-ring antar att producenterna litar på varandra: om en producent kraschar efter att ha tagit hand om `tail` men innan den publicerar `slot.turn`, kommer konsumenten att stanna vid den ofullbordade platsen.

`ShmPagedSlab<T: ShmPlain>` allokerar platser inom ett förhandsmappat område med fast storlek och tillhandahåller `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` och `for_each_live`.

Om stängningen i `update` orsakar en panik återställs platsen till sitt `TAG_LIVE`-tillstånd från före uppdateringen, innehållet skrivs inte om och det gamla handtaget förblir giltigt. Allokerade platser får även bitar i bitkartan som av misstag rensats av en försenad `free` återställda.

Om en skrivare kraschar mitt under `alloc` eller `update` kommer platsen permanent att stanna i ett skrivtillstånd: `free`, `update` och `try_read_snapshot` misslyckas alla för den, och platsen kommer inte att allokeras igen. Kraschgränserna på ringens sida beskrivs i moduldokumentationen i `src/shm_ring.rs`; denna punkt gäller för slab-sidan.

Platsernas tillstånd markeras med `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` och `TAG_RETIRED`; när generationen når `SHM_GEN_MAX` pensioneras platsen permanent. `ShmHandle` paketerar sidnummer, platsnummer och generation samt tillhandahåller `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` och `from_u64`.

`ShmError` innehåller `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` och `SlabFull`. `ShmSlabHdr` är den exporterade slab-huvudstrukturen; platsstrukturen exporteras inte externt.

## Detaljerad prestandautvärdering

${ ./bench/detail.md }
