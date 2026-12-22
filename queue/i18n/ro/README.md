# hio_queue

Componente de cozi fără blocare și memorie partajată între procese din timpul de execuție al lui hio. Oferă inele delimitate, preluare cu capacitate de 1, cozi segmentate nelimitate, precum și inele și slaby paginate pe hărțiri de memorie partajată. Latura de trezire oferă semnale tri-stare, backoff conștient de topologie, așteptare pe adresă în proces și drivere futex și wait-on-address între procese.

Cozile în sine folosesc doar operații atomice; parcare și trezire se fac prin apeluri de sistem ale platformei, cu retragere pe tabele de butoaie cu variabile de condiție în proces, pe sistemele fără primitive de așteptare pe adresă. Inelele, sloturile unice și cozile segmentate din proces sunt unificate sub interfața `RawQueue`; selecționatorii și logica de așteptare nu trebuie să distingă tipurile concrete de cozi.

## Evaluări de performanță

${ ./bench.md }

## Caracteristici de bază

- Izolare pe linia de memorie cache: `CachePad` aliniază la linia de memorie cache a arhitecturii țintă (128 de octeți pentru x86_64, aarch64, arm64ec, powerpc64); cursorii producătorului și consumatorului se află pe linii diferite, evitând partajarea falsă.
- Inele delimitate: matricea de sloturi pentru `SpscRing`, `MpscRing`, `MpmcRing` este dispusă după capacitatea logică; numerele de bilet sără pozițiile finale nefolosite la fiecare tură, iar producătorul nu citește cursorul consumatorului pe calea rapidă. `SpscRing` și `LazySpscRing` suportă inserare și extragere în lot, `MpscRing` suportă extragere în lot; `LazySpscRing` nu aloca memoria pentru sloturi înainte de prima scriere.
- Preluare într-un singur slot: `OneSpsc` folosește un singur slot și un cuvânt de stare atomic, `OneMpsc` și `OneMpmc` folosesc dublu slot și numere de bilet; capacitatea logică este fixă la 1, stocarea este inline, fără alocare din heap.
- Cozi segmentate: `SpscSeg`, `MpscSeg`, `MpmcSeg` au capacitate nelimitată; mesajele sunt organizate în blocuri, blocurile citite integral trec în piscina de rezervă, iar în regim staționar alocatorul nu este apelat repetat.

  Fiecare slot din bloc poartă stările `WRITE`, `READ`, `DESTROY`, iar ultimul cititor recuperează întregul bloc.

  Producătorul preia numărul de bilet prin CAS; producătorul care preia ultimul slot disponibil dintr-un bloc instalează blocul succesor înainte de a scrie valoarea, astfel încât consumatorul care caută blocul succesor să nu traverseze un bloc deja recuperat.

  Consumatorii `MpscSeg` citesc doar sloturile publicate; consumatorii `MpmcSeg` preiau mai întâi numărul de bilet, apoi așteaptă ca producătorul corespunzător să scrie valoarea.

  MPMC nelimitat mai include și `MpmcShardSeg` cu fâșii pe firul de producător: fiecare fâșie este o coadă segmentată independentă, fiecare păstrând întregul protocol de recuperare; producătorii și consumatorii nu mai concurează pe aceeași linie de bilete, iar consumatorii scanează doar fâșiile folosite, conform bitgramului `used`.

  Fâșiile sunt instalate la cerere, fiecare păstrând un număr redus de blocuri de rezervă; fâșiile nefolosite nu aloca blocuri de mesaje.
- Semnale de trezire: `AwakeFlag` menține cele trei stări `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` returnează direct când ținta este deja trează, când detectează o altă trezire încă în curs așteaptă mai întâi ca preluarea să se finalizeze, iar la retragere reia preluarea și inițiază apelul de sistem; `reset_to_idle` returnează treziri care concurează cu adormirea, evitând pierderea unei treziri.
- Portă de odihnă unificată: `SleepGate` grupează starea porții, umplerea liniei de memorie cache și perechea `light_barrier` / `heavy_barrier` într-un singur loc, folosit comun de selecționatori, nucleul de execuție și bucla de interfață. Stările sunt `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: după preluare se oprește mai întâi la `PENDING`, abia când trezirea reușește se setează `SIGNALED`, la eșec se revine la `ARMED`; astfel, partea care vede o preluare în curs va aștepta finalizarea acesteia, nu va trata o trezire nedistribuită ca fiind notificată. `AwakeFlag` retrage bitul `NOTIFIED` la eșecul trezirii, astfel încât reluarea să nu fie blocată de propria marcă anterioară.
- Preluare unică: `oneshot` publică valoarea și trezirea într-un singur `fetch_or`, iar primitorul o poate prelua cu o singură citire; wakerul asincron este stocat inline, poll-ul repetat nu reclonează, se suportă poll asincron, primire fără blocare, anulare la primire și închidere bazată pe drop.
- Backoff și parcare: `Backoff` și `BackoffCfg` avansează pe două niveluri de buget: spin și yield; valorile implicite sunt alese în funcție de arhitectură și de numărul de procesoare disponibile, iar `set_cfg` poate suprascrie configurația globală. Modulul `park` oferă `wait`, `wait_timeout`, `wake_one`, `wake_all` în proces, precum și `Doorbell` cu bariere asimetrice pereche.
- Interfața de cozi brute: `RawQueue` unifică inserare, extragere, interogare de lungime și capacitate; `RawSelectQueue` folosește `try_select` pentru a obține token și `read_token` pentru a deplasa elementul; implementarea MPMC ocupă sloturi în faza de selecție.
- Amprenta de layout a antetului de memorie partajată este calculată printr-un FNV-1a local; inelele și slab-urile partajate nu folosesc librării de hash; `ihash` este folosit doar pentru cache-ul tabelului de așteptare pentru semnalele cu nume din Windows.
- Așteptare între procese: `OsSharedPark` implementează `SharedPark` din [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); pe macOS se folosește `os_sync_wait_on_address`, pe Linux se folosește `FUTEX_WAIT_BITSET` cu termene limită pe ceas monoton. `ShmParkTable` și `ShmParkCtx` plasează tabelul de contor de așteptare în harta partajată și calculează deplasările față de adresa de bază a hărții.
- Inele și slaby de memorie partajată: `ShmSpscRing` și `ShmMpscRing` reprezintă punctatoarele interne ca deplasări în octeți față de adresa de bază a hărții, pot fi atașate la adrese virtuale diferite în procese diferite; `ShmPagedSlab` oferă citiri de instantaneu prin pagini fixe, bitgram și seqlock generațional.

## Comutatoare de funcții

- `default`: activează simultan `std` și `shm`.
- `std`: activează în corespunzător `hio_trait/std`, `thiserror?/std`, `libc` și (doar pentru ținte Windows) `ihash`. Noul modul de așteptare pe adresă în proces și clopoțel (`park`, `Doorbell`, `OsSharedPark`), preluarea unică `oneshot`, convertirea `ShmError` în `std::io::Error` și detectarea configurației de backoff după numărul de procesoare; tabelul de așteptare pentru semnalele cu nume din Windows folosește `ihash`.
- `shm`: Introducerea `thiserror`. Adăugate `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` și `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: activează implicit și `std`. Adăugate contoare de backoff și de citiri inflight la nivel de thread (`spin_stat::Stats`, `take` și `record_*`), pentru ca instrumentele de măsurare să poată atribua așteptarea unui anumit thread; contoarele selectorului se află în `hio_chan::spin_stat`. Oprită implicit; odată activată, fiecare pas de backoff adaugă câteva instrucțiuni.

Cu `std` dezactivat (`--no-default-features`), întregul crate se compilează cu `#![no_std]` + `alloc`: inelele în proces, cozile cu slot unic, cozile segmentate, `Backoff`, `AwakeFlag` și `ShmParkTable`/`ShmParkCtx` rămân disponibile; faza de cedare a backoff-ului se reduce la `core::hint::spin_loop()`, iar barierele folosesc `fence` hardware pur. `park`, `Doorbell`, `OsSharedPark` și conversia la `std::io::Error` sunt eliminate. Dezactivarea suplimentară a `shm` mai scoate inelele de memorie partajată, slab-ul de memorie partajată, `ShmError` și dependența de `thiserror`; la acel moment, arboarea de dependențe nu mai conține `std`, `libc` sau `windows-sys`.

## Structura fișierelor

Doar implementările la care se face referință extern prin cale de modul păstrează `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); restul modulelor sunt private, iar elementele publice sunt exportate uniform, plat, din rădăcina crate-ului.

- `src/lib.rs`: declarații de module, control prin feature-uri și exporturi publice.
- `src/raw.rs`: trăsăturile `RawQueue` și `RawSelectQueue`.
- `src/pad.rs`: învelirea de aliniere pe linie de caché, `CachePad`.
- `src/lap.rs`: operațiile cu numere de bilet și maparea pe sloturi pentru inelele cu limită.
- `src/heap.rs`: loturi mai mari pentru recuperarea din stivă sub glibc, pentru a evita ca fiecare eliberare să declanșeze un `malloc_trim`.
- `src/shm_util.rs`: funcții auxiliare pentru aliniere, calculul layout-ului și verificarea limitelor în zona partajată.
- `src/spsc_ring.rs`: inel SPSC cu limită și varianta cu alocare leneșă.
- `src/mpsc_ring.rs`: inel MPSC cu limită.
- `src/mpmc_ring.rs`: inel MPMC cu limită.
- `src/turn_ring.rs`: inelul de numere de bilet comun pentru `MpscRing` și `MpmcRing`, tip intern, neexportat.
- `src/seg_spare.rs`: piscina de blocuri de rezervă `SparePool` și protocolul de bloc `SpareBlock` pentru cozile segmentate, tipuri interne.
- `src/one.rs`: cozi SPSC, MPSC și MPMC cu capacitate 1.
- `src/seg_spsc.rs`: coadă segmentată SPSC nelimitată.
- `src/seg_mpsc.rs`: coadă segmentată MPSC nelimitată, lanț unic de numere de bilet, FIFO global între producători.
- `src/seg_shard.rs`: mecanismul de benzi comun pentru cozile MPSC și MPMC pe benzi: cache de benzi per thread, tabel de instalare leneșă, competiție la prima instalare, recuperarea blocurilor de rezervă, scanare bitmap și distrugere (feature-ul `std`).
- `src/seg_mpsc_shard.rs`: varianta pe benzi per thread de producător pentru MPSC nelimitată; fiecare bandă are un `MpscSeg` independent, FIFO în același thread, neordonat între threads (feature-ul `std`).
- `src/seg_mpmc.rs`: coadă segmentată MPMC nelimitată, lanț unic de numere de bilet, FIFO global între producători.
- `src/seg_mpmc_shard.rs`: varianta pe benzi per thread de producător pentru MPMC nelimitată; fiecare bandă are un `MpmcSeg` independent, consumatorii scanează toate benzile; FIFO în același thread, neordonat între threads (feature-ul `std`).
- `src/awake.rs`: flag de trezire cu trei stări.
- `src/sleep_gate.rs`: poartă de somn `SleepGate`, inclusiv starea de preluare în curs `PENDING`.
- `src/oneshot.rs`: transfer unic al unei valori, `OneshotTx`, `OneshotRx` și `oneshot` (feature-ul `std`).
- `src/backoff.rs`: backoff cu așteptare pe loc (spin) și cedare.
- `src/park.rs`: așteptare pe adresă în proces, trezire și clopoțel (doorbell) (feature-ul `std`).
- `src/barrier.rs`: bariere de memorie la granița de trezire, împărțite în patru grupuri.
  - Perechi asimetrice: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Pe Linux, la înregistrarea `membarrier` expedited, calea fierbinte nu implică nicio gardă hardware; pe Windows se folosește `compiler_fence` plus `FlushProcessWriteBuffers` pe calea rece. `light_barrier_free` raportează dacă jumătarea ușoară locală scapă de garda hardware, lăsând apelatorul să aleagă între cele două protocoale.
  - Simetric SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Funcții auxiliare de sondare după RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Gardă de parcare: `park_fence`.
- `src/park_shared.rs`: motorul `SharedPark` între procese (feature-ul `std`) și tabelul de așteptare partajată disponibil și fără `std`.
- `src/shm_ring.rs`: inele SPSC și MPSC de memorie partajată (feature-ul `shm`).
- `src/shm_slab.rs`: slab paginat de memorie partajată (feature-ul `shm`).
- `src/spin_stat.rs`: contoare de backoff și de citiri inflight la nivel de thread (feature-ul `spin-stats`).
- `src/error.rs`: `ShmError` (feature-ul `shm`).

## Utilizare și interfață

Cozile de tip inel, singur slot și segmentate, definite în-proces, implementează toate `hio_queue::RawQueue`. Metodele de punct de extremitate pentru push și pop sunt `unsafe`: apelantul trebuie să garanteze că fiecare coadă are doar numărul admis de producători și consumatori — SPSC: un producător, un consumator; MPSC: mai mulți producători, un consumator; MPMC: orice număr. `len`, `cap`, `is_empty` și `is_full` sunt cursori în doar-citire, partajabili în mod sigur. `MultiProducer` și `MultiConsumer` marchează cozile care permit mai mulți producători sau consumatori; canalele de nivel superior se bazează pe această marcă pentru a limita clonarea manipulelor de punct de extremitate. `LazySpscRing` implementează doar `RawQueue`; celelalte inele delimitate, cozi de un singur slot și cozi segmentate implementează și `RawSelectQueue`, pentru extragerea în două faze de către selector.

### Inel delimitat

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Acest exemplu este singurul producător și consumator.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Versiunea completă, rulatbilă, se găsește în `examples/queue_basic.rs` (demonstrează simultan trecerea de un singur slot și cozile segmentate).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` creează cozi cu capacitate logică de `cap`.

`SpscRing` și `LazySpscRing` ofer `unsafe push_batch` și `unsafe pop_batch`; `MpscRing` oferă `unsafe pop_batch` (apelantul trebuie să fie singurul consumator). `unsafe pop_batch_mapped` din SPSC avansează cursorul consumatorului chiar și când closure-ul de mapare intră în panic; sloturile deja extrase nu mai sunt citite; closure-ul de mapare nu trebuie să apeleze înapoi același inel. `LazySpscRing` nu alocă matricea de sloturi înainte de prima scriere; `is_allocated` raportează această stare.

`MpscRing` și `MpmcRing` partajă inelul intern de numere de tură `TurnRing`; locația sloturilor se determină după numărul de tură, elementele se publică prin ștampile de slot `Release` și bariere asimetrice (barieră ușoară pe partea producătorului, barieră grea pe partea așteptării), pereche cu sondarea cozilor goale de către selector; consumatorul `MpscRing` scrie doar propriul cuvânt de cache, fără CAS.

### Trecere de un singur slot și cozi segmentate

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Acest exemplu este singurul producător și consumator.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` nu primesc capacitate; capacitatea logică este fixă la 1, iar starea și slotul sunt inline în struct.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` creează cozi nelimitate. `push` nu returnează eșec, dar este `unsafe`; apelantul trebuie să fie singurul producător; `try_pop` impune de asemenea un singur consumator. `trim_spare` eliberează blocurile din piscina de rezervă și returnează numărul de blocuri eliberate.

### Trezire, retragere și parcare

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Emitent: returnează true dacă ținta este deja trează, fără apel de sistem; dacă o trezire în curs nu s-a finalizat, inițiază singur apelul de sistem
let already_awake = flag.mark_notified();
// Bucla țintei: publică IDLE, returnează dacă există o trezire concurentă
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Versiunea completă, rulatbilă, se găsește în `examples/wake_backoff.rs`.

`new` din `AwakeFlag` returnează starea `AWAKE`; `set_awake` curăță notificarea în așteptare, `reset_to_idle` publică `IDLE` înainte de intrarea în somn. `mark_notified` înregistrează trezirea și raportează dacă este necesar un apel de sistem în curs: dacă ținta este trează, returnează adevărat; dacă este setat doar bitul `NOTIFIED`, înseamnă că apelul unui alt emitent este încă în curs — se face mai întâi o așteptare cu rotire delimitată pentru a-i permite să se finalizeze; dacă ținta trece la `AWAKE`, se consideră livrată; dacă primirea este retrasă, se reface primirea și se returnează fals, iar apelantul inițiază apelul de sistem.

`BackoffCfg::new(spin_limit, yield_limit)` specifică bugetul; `Backoff::new` folosește configurația globală curentă, `with_cfg` folosește o configurație explicită, `with_profile` primește adâncimile de rotire și cedare derivate din `HardwareProfile`, `for_selector_wait` este folosit pentru așteptarea blocantă a selectorului. `spin`, `snooze`, `yield_now` avansează secvența, `is_done` raportează epuizarea bugetului, `reset` repornește. `set_cfg` suprascrie configurația la nivel de proces, `active_cfg` returnează configurația efectivă.

Metodele `wait`, `wait_timeout`, `wake_one`, `wake_all` din modulul `hio_queue::park` operează pe `AtomicU32`. `Doorbell` oferă `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` și `park_until`.

### Interfața coziei brute

`RawQueue` define `Item` și `IS_BOUNDED` și oferă următoarele metode:

- `unsafe try_push_ptr`: mută un element din pointer; la succes, proprietatea trece cozii.
- `unsafe try_push`, `unsafe try_push_one`: push pe valoare; la eșec, returnează valoarea originală; apelantul trebuie să fie un producător admis de coadă. `try_push_one` sondează o singură dată: inelul plin eșuează imediat, fără rotire de grație pentru extremitatea blocantă a emitentului, lăsând emisia asincronă și `try_send` să gestioneze singure bugetul de reluare.
- `unsafe try_pop`, `unsafe try_pop_final`: pop un element; apelantul trebuie să fie un consumator admis de coadă, iar ultima este destinată revizuirii pe căile de așteptare și selecție.
- `len`, `cap`, `is_empty`, `is_full`: interoghează lungimea și capacitatea; pentru cozile nelimitate, `cap` returnează `None`.

`RawSelectQueue` adaugă `Token` și `CLAIM_ON_SELECT` și oferă:

- `unsafe try_select`: încearcă să selecționeze următorul element citibil și returnează tokenul; dacă `CLAIM_ON_SELECT` este true, ocupă simultan slotul.
- `unsafe read_token`: extrage elementul pe token.
- `unsafe drop_token`: abandonează token-ul de ocupare de slot necitit; trebuie apelat când `CLAIM_ON_SELECT` este true.

`CLAIM_ON_SELECT` este true pentru `MpmcRing`, `OneMpmc`, `MpmcSeg` și `MpmcShardSeg`; pentru celelalte implementări este false.

`CachePad<T>` aliniază valoarea pe linia de cache; se construiește cu `CachePad::new`, iar câmpul public poartă direct valoarea internă.

### Așteptare interprocese

`OsSharedPark` implementează `wait_u32`, `wake_one` și `wake_all` din `hio_trait::SharedPark`. Pe macOS, `os_sync_wait_on_address` este rezolvat prin `dlsym`; pe Linux se folosește `FUTEX_WAIT_BITSET` cu termen limită pe ceasul monoton; Miri folosește o tabelă in-process; pe alte sisteme se returnează `Unsupported`. Tabela in-process este împărțită pe coșuri după hash de adresă; `wake_one` trezește întregul coș, iar ceilalți așteptători din coș re-verifică valorile respective și reopresc așteptarea; adresele în conflict nu pierd trezirea.

`ShmParkTable<BUCKET>` este tabela de contorizare a așteptărilor situată în antetul zonei partajate, conține `magic`, `region_hash` și `wait_cnt_li`; inițializarea se realizează cu `init_in_place(region_hash)`. Fiecare cuvânt de coș pune epoch-ul rotativ în cei 16 biți de sus și numărul de așteptări din epoch-ul curent în cei 16 biți de jos. Așteptarea interprocese pe Windows rotează 16 semafoare cu nume după `epoch & 15`; adresele diferite din același coș nu se fură între ele trezirea.

`ShmParkCtx::new(table, base_addr)` leagă tabela de așteptare de adresa de bază a mapării procesului curent; `rel_offset` convertește adresa atomică într-o deplasare relativă în mapare. Pe Windows, contextul deține pozele semafoarelor cu nume deschise pentru așteptarea interprocese; acestea se închid prin `CloseHandle` odată cu distrugerea contextului, neexistând o cache permanentă la nivel de proces.

### Inele de memorie partajată și structură paginată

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

Versiunea completă, funcțională se găsește în `examples/shm_ring.rs`.

Adresa de bază a zonei partajate pentru `ShmSpscRing` și `ShmMpscRing` este aliniată la cel puțin 128 de octeți; `ShmRingHdr`, `ShmProducerLine` și `ShmConsumerLine` se află la deplasările 0, 128 și 256, respectiv. Tipul de element al ambelor inele impune `Copy`; `ShmPagedSlab` impune `ShmPlain`, adică un tip `Copy` fără padding, fără pointeri, cu orice model de biți valid; scalarii și artele sunt deja implementate. `usize` și `isize` sunt utilizate cu aceeași lățime de cuvânt pe ambele părți; la partajare între arhitecturi diferite trebuie folosite tipuri cu lățime fixă.

Structurile proprii cu `#[repr(C)]` pot fi implementate manual când câmpurile nu au padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Câmpurile sunt aranjate strâns, fără padding; toate modelele de biți pentru întregi sunt valide.
unsafe impl ShmPlain for Row {}
```

Construcție și atașare:

- `required_byte_len(cap)` returnează numărul exact de octeți.
- `init_in_slice` inițializează într-o slice scriibilă.
- `unsafe init_raw` inițializează pe un pointer de mapare brută.
- `unsafe attach_raw` și `unsafe attach_shm` atașează pe o mapare deja inițializată; `attach_shm` primește `hio_trait::ShmRegion`.

`ShmSpscRing` oferă `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` oferă `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Inelul SPSC izolează stările producătorului și consumerului; este potrivit ca fiecare PID de proces de lucru să folosească un inel. Inelul MPSC presupune încredere între producători: dacă un producător se oprește între revendicarea lui `tail` și publicarea lui `slot.turn`, consumerul va rămâne blocat pe acel slot neterminat.

`ShmPagedSlab<T: ShmPlain>` alocează sloturi într-o zonă de mapare predefinită; oferă `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` și `for_each_live`.

În caz de panic în închisoarea de la `update`, slotul revine la starea `TAG_LIVE` de dinainte de actualizare, sarcina nu este rescrisă, iar manelele vechi rămân valide. Un slot alocat va repara bitul din bitmap curățat prin eroare de un `free` întârziat.

Dacă scriitorul se oprește la jumătatea lui `alloc` sau `update`, slotul rămâne permanent în starea de scriere: `free`, `update` și `try_read_snapshot` eșuează uniform pentru el, iar slotul nu va mai fi alocat. Granița de panică pe partea inelului este descrisă în documentația modulului din `src/shm_ring.rs`; pe partea slabului, aceasta este această notă.

Starea slotului este marcată cu `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; după ce generația atinge `SHM_GEN_MAX`, slotul este retras permanent. `ShmHandle` împachetează indexul de pagină, indexul de slot și generația; oferă `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` și `from_u64`.

`ShmError` conține `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` și `SlabFull`. `ShmSlabHdr` este structura de antet a slabului, exportată extern; structura de slot nu este exportată.

## Detalii evaluare de performanță

${ ./bench/detail.md }
