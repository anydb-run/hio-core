# hio_queue

Komponenty fronty bez zámků a sdílené paměti mezi procesy v běhovém prostředí hio. Nabízí omezený kruh, přenos s kapacitou 1, neomezenou segmentovanou frontu, dále kruh a stránkovací slab na mapování sdílené paměti. Strana probouzení poskytuje třístavové vlajky, topologicky citlivé zdržení, čekání na adresu uvnitř procesu a meziprocessové ovladače futex a wait-on-address.

Samotná fronta používá pouze atomické operace; zastavení a probouzení využívají systémová volání platformy, na systémech bez primitiv pro čekání na adresu se přechází na tabulku kbelíků podmínek uvnitř procesu. Kruh, jednokanálová a segmentovaná fronta uvnitř procesu jsou sjednoceny pod rozhraním `RawQueue`, takže volič a logika čekání nemusí rozlišovat konkrétní typ fronty.

## Testování výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Izolace cache line: `CachePad` je zarovnán podle délky cache line cílové architektury (x86_64, aarch64, arm64ec, powerpc64 mají 128 bajtů), kurzy producenta a konzumenta se nacházejí na různých řádcích, čímž se eliminuje pseudosdílení.
- Omezený kruh: pole slotů `SpscRing`, `MpscRing` a `MpmcRing` je uspořádáno podle logické kapacity, čísla lístků přeskakují nevyužitá místa na konci každého kola a producent ve rychlé cestě nečte kurz konzumenta. `SpscRing` a `LazySpscRing` podporují hromadné přidávání a odebírání, `MpscRing` podporuje hromadné odebírání; `LazySpscRing` nealokuje paměť pro sloty, dokud nenastane první zápis.
- Přenos s jedním slotem: `OneSpsc` používá jeden slot a atomické slovo stavu, `OneMpsc` a `OneMpmc` používají dva sloty a čísla lístků; logická kapacita je pevně stanovena na 1, data se ukládají inline a nedochází k alokaci na haldě.
- Segmentovaná fronta: `SpscSeg`, `MpscSeg` a `MpmcSeg` nemají horní mez kapacity, zprávy jsou uspořádány do bloků, přečtené bloky putují do rezervního fondu a ve stabilním stavu se alokátor opakovaně nevyvolává.

  Každý slot v bloku nese stavy `WRITE`, `READ` a `DESTROY`; celý blok recykluje poslední čtenář.

  Producent pomocí CAS přisvojí číslo lístku; producent, který si přisvojí poslední dostupný slot v bloku, před zápisem hodnoty nastaví navazující blok, takže konzument při hledání navazujícího bloku nepřeskočí již recyklovaný blok.

  Konzument `MpscSeg` čte pouze již publikované sloty; konzument `MpmcSeg` si nejprve přisvojí číslo lístku a poté čeká, až odpovídající producent do něj zapíše hodnotu.

  Neomezený MPMC nabízí také `MpmcShardSeg` rozdělený podle vláken producentů: každý pruh tvoří samostatnou segmentovanou frontu se svým vlastním kompletním protokolem recyklace, producenti a konzumenti již nesoutěží o stejnou řádku čísel lístků a konzumenti podle bitové mapy `used` skenují pouze využívané pruhy.

  Pruhy se vytvářejí podle potřeby a každý z nich si ukládá pouze malý počet rezervních bloků; nevyužívané pruhy nealokují bloky zpráv.
- Vlajka probouzení: `AwakeFlag` udržuje tři stavy `IDLE`, `NOTIFIED` a `AWAKE`; `mark_notified` v případě, že je cíl již probuzen, okamžitě vrátí hodnotu, při zjištění, že probouzení jiného procesu stále probíhá, nejprve počká na dokončení přisvojení, při stažení žádosti si znovu přisvojí a zahájí systémové volání; `reset_to_idle` vrací probouzení, o které probíhá soutěž s návratem do nečinnosti, aby nedošlo ke ztrátě probouzení.
- Jednotné spánkové brány: `SleepGate` sdružuje stav brány, vyplnění cache line a dvojice `light_barrier` / `heavy_barrier` na jednom místě, takže je mohou společně používat volič, jádro běhového prostředí a smyčka uživatelského rozhraní. Stavy jsou `IDLE`, `ARMED`, `PENDING` a `SIGNALED`: po přisvojení se proces nejprve zastaví ve stavu `PENDING`, po úspěšném probouzení se převede do `SIGNALED`, při neúspěchu se vrátí do `ARMED`. Strana, která vidí probíhající přisvojení, proto počká na jeho dokončení, místo aby považovala nedoručené probouzení za již oznámené. `AwakeFlag` při neúspěšném probouzení stáhne bit `NOTIFIED`, takže další pokus nebude zablokován vlastním předchozím označením.
- Jednorázový přenos: `oneshot` pomocí jediného `fetch_or` publikuje hodnotu a provede probouzení, takže příjemce ji může převzít jediným čtením; asynchronní waker je uložen inline, opakované dotazování nevyvolává duplicitní klonování; podporuje asynchronní dotazování, neblokovací příjem, zrušení na straně příjemce a uzavření na základě drop.
- Zdržení a zastavení: `Backoff` a `BackoffCfg` postupují podle dvouúrovňového rozpočtu pro otáčení a uvolnění procesoru; výchozí hodnoty se volí podle architektury a počtu dostupných CPU a `set_cfg` umožňuje přepsat globální konfiguraci. Modul `park` poskytuje vnitřní procesové volání `wait`, `wait_timeout`, `wake_one`, `wake_all` a také `Doorbell` s párovou asymetrickou bariérou.
- Rozhraní surových front: `RawQueue` sjednocuje přidávání, odebírání a dotazy na délku a kapacitu; `RawSelectQueue` pomocí `try_select` získává token a `read_token` přesouvá prvky, přičemž implementace MPMC rezervuje slot již ve fázi výběru.
- Otisk rozložení hlavy sdílené paměti se vypočítává lokálně pomocí FNV-1a; kruh a slab ve sdílené paměti nepoužívají knihovnu pro hasování; `ihash` slouží pouze k vyrovnávací paměti tabulky čekání na pojmenované semafory v Windows.
- Meziprocessové čekání: `OsSharedPark` implementuje `SharedPark` z [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS používá `os_sync_wait_on_address`, Linux používá `FUTEX_WAIT_BITSET` a časový limit od monotonních hodin. `ShmParkTable` a `ShmParkCtx` umisťují tabulku počtu čekání do sdíleného mapování a přepočítávají posuny podle základní adresy mapování.
- Kruh a slab ve sdílené paměti: `ShmSpscRing` a `ShmMpscRing` vyjadřují interní ukazatele jako bajtový posun od základní adresy mapování, takže je lze připojit na různých virtuálních adresách v různých procesech; `ShmPagedSlab` poskytuje snímky pro čtení pomocí pevných stránek, bitové mapy a generačního seqlocku.

## Ovládání funkcí

- `default`: současně zapíná `std` i `shm`.
- `std`: současně zapíná `hio_trait/std`, `thiserror?/std`, `libc` a (pouze pro cíle Windows) `ihash`. Přidává čekání na adresu uvnitř procesu a zvonky (`park`, `Doorbell`, `OsSharedPark`), jednorázový přenos `oneshot`, převod `ShmError` na `std::io::Error` a konfiguraci zdržení detekovanou podle počtu CPU; tabulka čekání na pojmenované semafory v Windows používá `ihash`.
- `shm`: Zaveden `thiserror`. Nové: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` a `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Současně zapne `std`. Nové: thread-localní backoff a počítadla inflight čtení (`spin_stat::Stats`, `take` a `record_*`), aby měřicí nástroje mohly přiřadit čekání konkrétnímu vláknu; počítadla selektoru jsou v `hio_chan::spin_stat`. Ve výchozím stavu vypnuto; po zapnutí přidá několik instrukcí na každý krok backoffu.

Při vypnutém `std` (`--no-default-features`) se celý crate kompiluje s `#![no_std]` + `alloc`: procesní kruhy, jednorázové fronty, segmentované fronty, `Backoff`, `AwakeFlag` a `ShmParkTable`/`ShmParkCtx` zůstávají dostupné; fázové odevzdání backoffu se degraduje na `core::hint::spin_loop()`, bariéry používají čisté hardwarové `fence`; `park`, `Doorbell`, `OsSharedPark` a konverze `std::io::Error` jsou odstraněny. Dálší vypnutí `shm` odstraní i sdílené paměťové kruhy, sdílený slab, `ShmError` a závislost na `thiserror`; v tomto případě strom závislostí neobsahuje `std`, `libc` ani `windows-sys`.

## Rozložení souborů

Pouze implementace referencované zvenčí podle cesty si drží `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); ostatní moduly jsou privátní, veřejné položky se plochše exportují z kořene crate.

- `src/lib.rs`: Deklarace modulů, feature brány a veřejný export.
- `src/raw.rs`: Trait `RawQueue` a `RawSelectQueue`.
- `src/pad.rs`: Obal `CachePad` pro zarovnání na cache řádek.
- `src/lap.rs`: Výpočet tiketů a mapování slotů pro omezený kruh.
- `src/heap.rs`: Hromadné uvolňování haldy pod glibc, aby se `malloc_trim` nespouštěl při každém uvolnění.
- `src/shm_util.rs`: Pomocníci pro zarovnání, výpočet rozložení a kontrolu mezníků sdílené oblasti.
- `src/spsc_ring.rs`: Omezený SPSC kruh a varianta s línou alokací.
- `src/mpsc_ring.rs`: Omezený MPSC kruh.
- `src/mpmc_ring.rs`: Omezený MPMC kruh.
- `src/turn_ring.rs`: Tiketový kruh sdílený mezi `MpscRing` a `MpmcRing`, interní typ, neexportovaný.
- `src/seg_spare.rs`: Rezervní blok pool `SparePool` a blok protokol `SpareBlock` pro segmentované fronty, interní typ.
- `src/one.rs`: SPSC, MPSC, MPMC fronty s kapacitou 1.
- `src/seg_spsc.rs`: Neomezená SPSC segmentovaná fronta.
- `src/seg_mpsc.rs`: Neomezená MPSC segmentovaná fronta, jednotný řetězec tiketů, globální FIFO napříč producenty.
- `src/seg_shard.rs`: Běžný mechanismus drah pro rozdělené fronty MPSC a MPMC: thread cache drah, lenivá instalační tabulka, závod při prvním instalování, recycling rezervních bloků, bitmap scan a likvidace (feature `std`).
- `src/seg_mpsc_shard.rs`: Rozdělená varianta neomezené MPSC fronty dle producer vlákna, každá dráha má nezávislý `MpscSeg`; FIFO uvnitř jednoho vlákna, bez pořadí napříč vlákny (feature `std`).
- `src/seg_mpmc.rs`: Neomezená MPMC segmentovaná fronta, jednotný řetězec tiketů, globální FIFO napříč producenty.
- `src/seg_mpmc_shard.rs`: Rozdělená varianta neomezené MPMC fronty dle producer vlákna, každá dráha má nezávislý `MpmcSeg`; konzument skenuje všechny dráhy; FIFO uvnitř jednoho vlákna, bez pořadí napříč vlákny (feature `std`).
- `src/awake.rs`: Třistavový wake flag.
- `src/sleep_gate.rs`: Spací brána `SleepGate` se stavem v průběhu `PENDING`.
- `src/oneshot.rs`: Jednorázový přenos jedné hodnoty `OneshotTx`, `OneshotRx` a `oneshot` (feature `std`).
- `src/backoff.rs`: Spin a yield backoff.
- `src/park.rs`: Očekávání, probuzení a doorbell pro adresy v procesu (feature `std`).
- `src/barrier.rs`: Paměťové bariéry na hranicích wake, rozdělené do čtyř skupin.
  - Asymetrické párování: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Při registraci expedited `membarrier` na Linuxu má hot path nula hardwarových fence, na Windows jde `compiler_fence` plus cold path `FlushProcessWriteBuffers`; `light_barrier_free` nahlásí, zda je lehká polovina na tomto hostiteli bez hardwarové fence, aby volající mohl vybrat mezi oběma protokoly.
  - Symetrické SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pomocníci pro prokázání po RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Park fence: `park_fence`.
- `src/park_shared.rs`: Meziprocesový řidič `SharedPark` (feature `std`) a sdílená čekací tabulka bez `std`.
- `src/shm_ring.rs`: SPSC a MPSC kruhy ve sdílené paměti (feature `shm`).
- `src/shm_slab.rs`: Paginovaný slab ve sdílené paměti (feature `shm`).
- `src/spin_stat.rs`: Thread-localní backoff a počítadla inflight čtení (feature `spin-stats`).
- `src/error.rs`: `ShmError` (feature `shm`).

## Použití a rozhraní

V rámci procesu cyklické fronty, fronty s jediným slotem i segmentované fronty implementují `hio_queue::RawQueue`. Metody na koncových bodech pro vkládání a odebírání jsou `unsafe`: volající musí zaručit, že každá fronta má pouze povolený počet výrobců a konzumentů – SPSC jeden výrobce a jeden konzument, MPSC více výrobců a jeden konzument, MPMC libovolný počet. `len`, `cap`, `is_empty` a `is_full` jsou pouze pro čtení a jejich ukazatele lze bezpečně sdílet. Označení `MultiProducer` a `MultiConsumer` signalizují, že fronta umožňuje více výrobců nebo konzumentů; nadřazené kanály na tomto základě omezují klonování koncových handleů. `LazySpscRing` implementuje pouze `RawQueue`; zbývající omezené cyklické fronty, fronty s jediným slotem a segmentované fronty zároveň implementují `RawSelectQueue`, aby je volič mohl využít ke dvoustupňovému načítání.

### Omezené cyklické fronty

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// BEZPEČNOST: Tento příklad používá jediného výrobce a jediného konzumenta.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Úplnou spustitelnou verzi najdete v `examples/queue_basic.rs` (demonstruje předávání prostřednictvím jediného slotu i segmentované fronty).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` a `MpmcRing::new(cap)` vytvářejí fronty s logickou kapacitou `cap`.

`SpscRing` a `LazySpscRing` poskytují `unsafe push_batch` a `unsafe pop_batch`, zatímco `MpscRing` poskytuje `unsafe pop_batch` (volající musí být jediným konzumentem). U SPSC `unsafe pop_batch_mapped` posouvá ukazatel konzumenta i v případě, že mapovací uzávěr vyvolá panic; již odebrané sloty se znovu nepřečtou. Mapovací uzávěr nesmí volat tentýž cyklus znovu. `LazySpscRing` před prvním zápisem nealokuje pole slotů; stav alokace hlásí `is_allocated`.

`MpscRing` a `MpmcRing` sdílejí interní cyklus čísel lístků `TurnRing`, pomocí něhož určují pozice slotů. Prvky zveřejňují pomocí značky slotu `Release` a asymetrických bariér (lehká bariéra pro výrobce, silná bariéra pro čekající konzumenty), které odpovídají detekci prázdných front ve voliči. Konzumní strana `MpscRing` zapisuje pouze do vlastní vyrovnávací paměti a nepoužívá CAS.

### Předávání prostřednictvím jediného slotu a segmentované fronty

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// BEZPEČNOST: Tento příklad používá jediného výrobce a jediného konzumenta.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` a `OneMpmc::new()` nepřijímají kapacitu; jejich logická kapacita je pevně stanovena na 1 a stav i sloty jsou vloženy přímo do struktury.

`SpscSeg::new()`, `MpscSeg::new()` a `MpmcSeg::new()` vytvářejí neomezené fronty. `push` nevrací chybu, ale je `unsafe`, protože volající musí být jediným výrobcem; `try_pop` rovněž vyžaduje jediného konzumenta. `trim_spare` uvolňuje bloky ze záložního fondu a vrací jejich počet.

### Probuzení, backoff a parkování

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Odesílatel: pokud je cíl již probuzen, vrátí true a systémový hovor není potřeba; pokud probuzení v cestě ještě nebylo dokončeno, zahájí systémový hovor sám
let already_awake = flag.mark_notified();
// Cílový cyklus: oznámí IDLE a vrátí, zda existuje konkurenční probuzení
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Úplnou spustitelnou verzi najdete v `examples/wake_backoff.rs`.

`new` u `AwakeFlag` vrací stav `AWAKE`; `set_awake` odstraňuje čekající oznámení a `reset_to_idle` před uspáním oznámí `IDLE`. `mark_notified` zaznamená probuzení a hlásí, zda bylo potřeba systémové volání: pokud je cíl probuzen, vrátí true. Pokud je nastaven pouze bit `NOTIFIED`, znamená to, že volání jiného odesílatele stále probíhá; nejprve se omezeně točí, aby uvolnil procesor a počkal na dokončení. Pokud se cíl změní na `AWAKE`, považuje se oznámení za doručené; pokud je nárok stažen, nárok převezme znovu a vrátí false, takže systémové volání musí zahájit volající.

`BackoffCfg::new(spin_limit, yield_limit)` určuje rozpočet; `Backoff::new` používá aktuální globální konfiguraci, `with_cfg` explicitní konfiguraci, `with_profile` přijímá `HardwareProfile` a odvozuje hloubku točení a uvolnění procesoru a `for_selector_wait` slouží k blokovací čekání ve voliči. `spin`, `snooze` a `yield_now` posouvají posloupnost, `is_done` hlásí vyčerpání rozpočtu a `reset` jej restartuje. `set_cfg` přepíše konfiguraci na úrovni procesu a `active_cfg` vrací aktuálně použitou konfiguraci.

`wait`, `wait_timeout`, `wake_one` a `wake_all` v modulu `hio_queue::park` operují na `AtomicU32`. `Doorbell` poskytuje `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` a `park_until`.

### Rozhraní pro primitivní fronty

`RawQueue` definuje `Item` a `IS_BOUNDED` a poskytuje následující metody:

- `unsafe try_push_ptr`: přesune jeden prvek z ukazatele; při úspěchu přechází vlastnictví na frontu.
- `unsafe try_push` a `unsafe try_push_one`: vloží prvek podle hodnoty a v případě neúspěchu vrátí původní hodnotu; volající musí být jedním z povolených výrobců této fronty. `try_push_one` provede pouze jediné zkoušení: při plném cyklu okamžitě selže a nespustí toleranční točení blokovacího odesílatele, což umožňuje asynchronnímu odesílání a `try_send` samostatně řídit rozpočet na opakované pokusy.
- `unsafe try_pop` a `unsafe try_pop_final`: odebere prvek; volající musí být jedním z povolených konzumentů této fronty. Druhá metoda slouží k opětovné kontrole v cestách čekání a voliče.
- `len`, `cap`, `is_empty` a `is_full`: dotazují se na délku a kapacitu; u neomezených front `cap` vrací `None`.

`RawSelectQueue` přidává `Token` a `CLAIM_ON_SELECT` a poskytuje:

- `unsafe try_select`: pokusí se vybrat další čitelný prvek a vrátí token; pokud je `CLAIM_ON_SELECT` true, zároveň si rezervuje slot.
- `unsafe read_token`: podle tokenu odebere prvek.
- `unsafe drop_token`: odhodí token zabírající slot, který nebyl přečten; je nutné ji zavolat, když je `CLAIM_ON_SELECT` nastaveno na true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` a `MpmcShardSeg` mají `CLAIM_ON_SELECT` nastaveno na true, ostatní implementace mají false.

`CachePad<T>` zarovnává hodnotu podle velikosti cache linky; konstruuje se pomocí `CachePad::new` a veřejná pole přímo nesou vnitřní hodnotu.

### Meziprocesové čekání

`OsSharedPark` implementuje metody `wait_u32`, `wake_one` a `wake_all` rozhraní `hio_trait::SharedPark`. macOS používá `dlsym` k vyhledání symbolu `os_sync_wait_on_address`, Linux používá `FUTEX_WAIT_BITSET` a časový limit monotónních hodin, Miri používá tabulku uvnitř procesu; ostatní systémy vracejí `Unsupported`. Tabulka uvnitř procesu rozděluje adresy do košů podle hashu; `wake_one` probudí celý koš, ostatní čekající v něm po opětovné kontrole svých hodnot znovu zastaví. Probuzení kvůli kolizi adres se neztratí.

`ShmParkTable<BUCKET>` je tabulka počtu čekajících umístěná v hlavičce sdílené oblasti; obsahuje `magic`, `region_hash` a `wait_cnt_li`, inicializaci provádí `init_in_place(region_hash)`. V slově každého koše jsou ve vyšších 16 bitech uložen střídající se epoch a v nižších 16 bitech počet čekajících v aktuální epochě. Meziprocesové čekání na Windows střídá 16 pojmenovaných semaforů podle `epoch & 15`; různé adresy ve stejném koši si navzájem neukradnou probuzení.

`ShmParkCtx::new(table, base_addr)` propojí tabulku čekajících se základní adresou mapování aktuálního procesu; `rel_offset` převádí atomární adresu na posun v rámci mapování. Na Windows tento kontext drží descriptory pojmenovaných semaforů otevřených pro meziprocesové čekání a při zničení kontextu je všechny zavře pomocí `CloseHandle`; trvalá meziprocesová cache již neexistuje.

### Struktury sdílené paměťové smyčky a stránkování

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

Úplně funkční verzi najdete v `examples/shm_ring.rs`.

Základní adresa sdílené oblasti u `ShmSpscRing` i `ShmMpscRing` musí být zarovnaná alespoň na 128 bajtů; `ShmRingHdr`, `ShmProducerLine` a `ShmConsumerLine` se nacházejí v posunech 0, 128 a 256. Typ prvků obou smyček musí implementovat `Copy`; `ShmPagedSlab` vyžaduje `ShmPlain`, tedy typ s `Copy` bez paddingu a bez ukazatelů, u něhož je platný libovolný bitový vzor; skalární typy a pole jsou již implementovány. `usize` a `isize` se používají při shodné šířce slova na obou stranách; při sdílení mezi různými architekturami je nutné použít typy s pevnou šířkou.

Vlastní strukturu s `#[repr(C)]` lze implementovat ručně, pokud pole neobsahují padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// BEZPEČNOST: Pole jsou uspořádána těsně bez paddingu a všechny celočíselné bitové vzory jsou platné.
unsafe impl ShmPlain for Row {}
```

Konstrukce a připojení:

- `required_byte_len(cap)` vrátí přesný počet potřebných bajtů.
- `init_in_slice` provede inicializaci do zapisovatelného řezu.
- `unsafe init_raw` provede inicializaci na surovém ukazateli mapování.
- `unsafe attach_raw` a `unsafe attach_shm` připojí strukturu k již inicializovanému mapování; `attach_shm` přijímá `hio_trait::ShmRegion`.

`ShmSpscRing` poskytuje `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` a `cap`. `ShmMpscRing` poskytuje `try_push`, `try_pop`, `len`, `is_empty` a `cap`.

SPSC smyčka odděluje stavy producenta a konzumenta, je tedy vhodná pro použití jedné smyčky na každý pracovní proces dle PID. MPSC smyčka předpokládá, že si producenti navzájem důvěřují: pokud producent zkolabuje poté, co si nárokuje `tail`, ale předtím, než zveřejní `slot.turn`, konzument se zastaví u tohoto neúplného slotu.

`ShmPagedSlab<T: ShmPlain>` přiděluje sloty v pevně předem mapované oblasti a poskytuje `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` a `for_each_live`.

Při panicu v uzávěře metody `update` se slot obnoví do stavu `TAG_LIVE` před aktualizací; uživatelská data nebyla přepsána a starý handle zůstává platný. Přiřazené sloty opraví bity v bitové mapě, které pozdější `free` neoprávněně vymazalo.

Pokud pisatel zkolabuje uprostřed `alloc` nebo `update`, slot navždy zůstane ve stavu zápisu: `free`, `update` i `try_read_snapshot` na něm selžou a tento slot již nebude znovu přidělen. Hranice kolize na straně smyčky jsou popsány v modulové dokumentaci souboru `src/shm_ring.rs`, tato poznámka se týká strany slabu.

Stavy slotů označují `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` a `TAG_RETIRED`; po dosažení `SHM_GEN_MAX` se slot trvale vyřadí. `ShmHandle` balí číslo stránky, číslo slotu a generaci a poskytuje `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` a `from_u64`.

`ShmError` obsahuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` a `SlabFull`. `ShmSlabHdr` je exportovaná struktura hlavičky slabu; struktury slotů se neexportují.

## Podrobnosti hodnocení výkonu

${ ./bench/detail.md }
