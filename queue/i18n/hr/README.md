# hio_queue

Komponenta hio za izvršavanje koja sadrži redove bez zaključavanja i zajedničku memoriju između procesa. Nudi ograničene prstenove, jednokapacitetne prijenose, neograničene segmentirane redove te prstenove i stranicirane slabe preslikane u zajedničku memoriju. Strana buđenja pruža trostanjske zastave, topološki osjetljivo odgađanje, čekanje adrese unutar procesa te futexe i pokretače wait-on-address između procesa.

Sam red koristi isključivo atomske operacije; zaustavljanje i buđenje obavljaju se sistemskim pozivima platforme, a na sustavima bez primitiva za čekanje adrese vraća se na tablicu spremnika uvjetnih varijabli unutar procesa. Prstenovi, redovi s jednim utorom i segmentirani redovi unutar procesa svi se usmjeravaju na sučelje `RawQueue`, pa selektor i logika čekanja ne moraju razlikovati konkretne tipove redova.

## Procjena performansi

${ ./bench.md }

## Ključne karakteristike

- Izolacija keš-redaka: `CachePad` poravnava prema veličini keš-redaka ciljne arhitekture (x86_64, aarch64, arm64ec, powerpc64 = 128 B), kursori proizvođača i konzumenta nalaze se u različitim redcima, čime se izbjegava lažno dijeljenje.
- Ograničeni prstenovi: Niz slotova za `SpscRing`, `MpscRing`, `MpmcRing` raspoređen je prema logičkom kapacitetu, brojači preskaču nepokršene pozicije na kraju svakog kruga, proizvođač na brzoj putanji ne čita kursor konzumenta. `SpscRing` i `LazySpscRing` podržavaju grupni push i pop, `MpscRing` podržava grupni pop; `LazySpscRing` ne dodjeljuje memoriju za slotove prije prvog zapisa.
- Prenos jednog slota: `OneSpsc` koristi jedan slot i atomarsku stanjnu riječ, `OneMpsc`, `OneMpmc` koriste dva slotova i brojače; logički kapacitet fiksiran je na 1, pohrana je inline, bez dodjele memorije na hrpi.
- Segmentirani redovi: `SpscSeg`, `MpscSeg` i `MpmcSeg` nemaju gornju granicu kapaciteta. Poruke su organizirane u blokove, a pročitani blokovi vraćaju se u spremnik rezervnih blokova, pa se u stabilnom stanju alokator ne poziva ponavljano.

  Svaki utor u bloku ima stanja `WRITE`, `READ` i `DESTROY`, a posljednji čitatelj preuzima cijeli blok radi povrata.

  Proizvođači pomoću CAS-a preuzimaju brojeve ulaznica; proizvođač koji preuzme posljednji slobodan utor u bloku instalira sljedeći blok prije nego što upiše vrijednost, tako da potrošač pri pronalaženju sljedećeg bloka neće preskočiti blok koji je već vraćen.

  Potrošači `MpscSeg` čitaju samo objavljene utor; potrošači `MpmcSeg` najprije preuzimaju broj ulaznice, a zatim čekaju da odgovarajući proizvođač upiše vrijednost.

  Neograničeni MPMC također ima `MpmcShardSeg` podijeljen po nitima proizvođača: svaka traka predstavlja zaseban segmentirani red sa vlastitim kompletnim protokolom povrata, pa proizvođači i potrošači više ne nadmeću se za isti redak brojeva ulaznica, a potrošači prema bitovnoj slici `used` skeniraju samo korištene trake.

  Trake se instaliraju po potrebi, a svaka pohranjuje samo nekoliko rezervnih blokova; za nekorištene trake ne dodjeljuju se blokovi poruka.
- Zastavica buđenja: `AwakeFlag` održava tri stanja `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` odmah vraća ako je cilj već budan, ako se otkrije da tuđe buđenje još nije završeno prvo čeka da se preuzimanje uspostavi, povlačenje ponovno preuzima i pokreće poziv sustava, `reset_to_idle` vraća buđenje koje se natječe s uspavavanjem, izbjegavajući izgubljeno buđenje.
- Ujednačena vrata za spavanje: `SleepGate` grupira stanje vrata, popunu keš-redaka i parove `light_barrier` / `heavy_barrier` na jednom mjestu, za korištenje selektora, runtime jezgre i UI petlje. Stanja su `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: nakon preuzimanja prvo staje na `PENDING`, uspješno buđenje postavlja `SIGNALED`, neuspjeh vraća na `ARMED`, pa strana koja vidi preuzimanje u tijeku čeka da se uspostavi, umjesto da nedoručenog buđenja tretira kao već obavijesćeno. `AwakeFlag` pri neuspješnom buđenju povlači `NOTIFIED` bit, ponovni pokušaj ne bude zaustavljen vlastitom prethodnom oznakom.
- Jednokratni prijenos: `oneshot` jednim pozivom `fetch_or` objavljuje vrijednost i budi primaoca, koji je može preuzeti jednim čitanjem; asinkroni wakeri pohranjuju se inline, a ponovljeno ispitivanje ne stvara ponovljene klonove. Podržani su asinkrono ispitivanje, neblokirajuće primanje, otkazivanje na strani primaoca i zatvaranje na temelju `drop`.
- Povlačenje i stajanje: `Backoff` i `BackoffCfg` napreduju prema dvoternom proračunu za prsten i prepustanje, zadane vrijednosti odabrane prema arhitekturi i broju dostupnih CPU-jeva, `set_cfg` može prekriti globalnu konfiguraciju. Modul `park` pruža unutar-procesne `wait`, `wait_timeout`, `wake_one`, `wake_all` te `Doorbell` s pariranim asimetričnim barijerama.
- Sirova sučelja redova: `RawQueue` ujedinjuje push, pop, upit duljine i kapaciteta; `RawSelectQueue` uzima token s `try_select`, pomiče element s `read_token`, MPMC implementacija zauzima slot u fazi selekta.
- Uzorak rasporeda zaglavlja zajedničke memorije izračunava lokalni FNV-1a, zajednički prstenovi i slabovi ne koriste hash biblioteke; `ihash` koristi se samo za keš tabele čekanja imenovanih semafora na Windowsu.
- Čekanje između procesa: `OsSharedPark` implementira `SharedPark` iz [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs). Na macOSu se koristi `os_sync_wait_on_address`, a na Linuxu `FUTEX_WAIT_BITSET` i krajnji rok postavljen monotonim satom. `ShmParkTable` i `ShmParkCtx` smještaju tablicu brojača čekanja u preslikanu zajedničku memoriju te pomake izračunavaju na temelju osnovne adrese preslikavanja.
- Zajednički prstenovi i slabovi u memoriji: `ShmSpscRing`, `ShmMpscRing` predstavljaju unutarnje pokazivače kao bajtni pomak od osnovne adrese mapiranja, mogu se vezati na različitim virtualnim adresama u različitim procesima; `ShmPagedSlab` koristi fiksne stranice, bitmapu i generacijski seqlock za čitanje snapshota.

## Zastavice značajki

- `default`: istodobno uključuje `std` i `shm`.
- `std`: uz to uključuje `hio_trait/std`, `thiserror?/std`, `libc` i (samo za ciljeve Windowsa) `ihash`. Dodani su čekanje adrese unutar procesa i zvončići (`park`, `Doorbell`, `OsSharedPark`), jednokratni prijenos `oneshot`, pretvorba `ShmError` u `std::io::Error` te konfiguracija odgađanja koja se prilagođava broju CPU-ova; tablica čekanja imenovanih semafora na Windowsu koristi `ihash`.
- `shm`: uvodi `thiserror`. Dodani su `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` te `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: uz to uključuje `std`. Dodani su lokalni odgađanje po nitima i brojač čitanja u tijeku (`spin_stat::Stats`, `take` i `record_*`), kako bi alati za mjerenje mogli pripisati čekanje pojedinim nitima; brojači selektora nalaze se u `hio_chan::spin_stat`. Zadano je isključeno; nakon uključivanja svaki korak odgađanja dodaje nekoliko naredbi.

Kada se `std` isključi (`--no-default-features`), cijeli paket kompilira se s `#![no_std]` + `alloc`: prstenovi unutar procesa, redovi s jednim utorom, segmentirani redovi, `Backoff`, `AwakeFlag` te `ShmParkTable`/`ShmParkCtx` i dalje su dostupni; faza predaje u odgađanju vraća se na `core::hint::spin_loop()`, a barijere koriste isključivo hardverske `fence` naredbe. `park`, `Doorbell`, `OsSharedPark` i pretvorba u `std::io::Error` uklanjaju se. Daljnje isključivanje `shm` uklanja i prstenove zajedničke memorije, slabe zajedničke memorije, `ShmError` te ovisnost o `thiserror`; tada stablo ovisnosti ne uključuje `std`, `libc` ni `windows-sys`.

## Raspored datoteka

Samo implementacije koje se izvana referenciraju putem putanje zadržavaju `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); ostali moduli privatni su, a javni elementi ravno se izvoze iz korijena krate.

- `src/lib.rs`: Deklaracije modula, zastavice značajki i javni izvozovi.
- `src/raw.rs`: `RawQueue` i `RawSelectQueue` traitovi.
- `src/pad.rs`: Keš-redak poravnanje omotač `CachePad`.
- `src/lap.rs`: Računanje brojača i mapiranje slotova za ograničene prstenove.
- `src/heap.rs`: smanjenje opsega povrata hrpe na glibc-u kako bi se izbjegao poziv `malloc_trim` pri svakom oslobađanju.
- `src/shm_util.rs`: pomoćne funkcije za poravnanje, izračun rasporeda i provjeru granica zajedničkog područja.
- `src/spsc_ring.rs`: Ograničeni SPSC prsten i lenja dodjela varijanta.
- `src/mpsc_ring.rs`: Ograničeni MPSC prsten.
- `src/mpmc_ring.rs`: Ograničeni MPMC prsten.
- `src/turn_ring.rs`: prsten brojeva ulaznica koji zajednički koriste `MpscRing` i `MpmcRing`; unutarnji tip, ne izvozi se vani.
- `src/seg_spare.rs`: spremnik rezervnih blokova `SparePool` i protokol blokova `SpareBlock` za segmentirane redove; unutarnji tipovi.
- `src/one.rs`: SPSC, MPSC, MPMC redovi kapaciteta 1.
- `src/seg_spsc.rs`: Neograničeni SPSC segmentirani red.
- `src/seg_mpsc.rs`: Neograničeni MPSC segmentirani red, jedina lanac brojača, globalni FIFO između proizvođača.
- `src/seg_shard.rs`: mehanizam traka koji zajednički koriste podijeljeni redovi MPSC i MPMC: predmemorija traka po nitima, tablica lenjive instalacije, nadmetanje pri prvoj instalaciji, povrat rezervnih blokova, skeniranje bitovne slike i uništavanje (značajka `std`).
- `src/seg_mpsc_shard.rs`: varijanta neograničenog MPSC-a podijeljena po nitima proizvođača; svaka traka ima zaseban `MpscSeg`, unutar iste niti redoslijed je FIFO, a između niti redoslijed nije zagarantiran (značajka `std`).
- `src/seg_mpmc.rs`: Neograničeni MPMC segmentirani red, jedina lanac brojača, globalni FIFO između proizvođača.
- `src/seg_mpmc_shard.rs`: varijanta neograničenog MPMC-a podijeljena po nitima proizvođača; svaka traka ima zaseban `MpmcSeg`, a potrošači skeniraju sve trake. Unutar iste niti redoslijed je FIFO, a između niti redoslijed nije zagarantiran (značajka `std`).
- `src/awake.rs`: Trofazijska zastavica buđenja.
- `src/sleep_gate.rs`: Spavačka vrata `SleepGate`, uključujući stanje preuzimanja u tijeku `PENDING`.
- `src/oneshot.rs`: Jednokratni prenos jedne vrijednosti `OneshotTx`, `OneshotRx` i `oneshot` (značajka `std`).
- `src/backoff.rs`: Povlačenje prstena i prepustanja.
- `src/park.rs`: Čekanje na adresi unutar procesa, buđenje i vrana (značajka `std`).
- `src/barrier.rs`: memorijske barijere na granicama buđenja, podijeljene u četiri skupine.
  - Asimetrično uparivanje: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Kada Linux registriše expedited `membarrier`, topla staza ima nula hardverskih brijegova; Windows koristi `compiler_fence` uz hladnu stazu `FlushProcessWriteBuffers`; `light_barrier_free` izvještava je li lokalni lakši segment oslobođen hardverskog brijega, omogućavajući pozivatelju odabir između dva protokola.
  - Simetrični SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pomoćne funkcije za otkrivanje nakon RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Brijeg za zaustavljanje: `park_fence`.
- `src/park_shared.rs`: Međuprocesni `SharedPark` pokretač (značajka `std`) i zajednička tabela čekanja dostupna bez `std`.
- `src/shm_ring.rs`: Zajednički prstenovi u memoriji SPSC i MPSC (značajka `shm`).
- `src/shm_slab.rs`: Zajednički paginirani slab u memoriji (značajka `shm`).
- `src/spin_stat.rs`: thread-lokalni backoff i inflight brojač očitavanja (značajka `spin-stats`).
- `src/error.rs`: `ShmError` (značajka `shm`).

## Korištenje i sučelja

Prstenovi, kolegi s jednim slотom i segmentne kolege unutar procesa implementiraju `hio_queue::RawQueue`. Metoda za ubacivanje i izvlačenje na krajnjim točkama su `unsafe`: pozivatelj mora zajamčiti da svaki koleg ima samo dozvoljen broj proizvođača i potrošača – za SPSC jednog proizvođača i jednog potrošača, za MPSC više proizvođača i jednog potrošača, za MPMC proizvoljan broj. `len`, `cap`, `is_empty` i `is_full` su kursori samo za čitanje i mogu se sigurno dijeliti. `MultiProducer` i `MultiConsumer` označavaju kolege koje dopuštaju više proizvođača ili potrošača; visokorazinski kanali prema tome ograničavaju kloniranje ručaka krajnjih točaka. `LazySpscRing` implementira samo `RawQueue`; ostali ograničeni prstenovi, kolegi s jednim slотom i segmentne kolege istovremeno implementiraju `RawSelectQueue`, za dvofazno očitavanje selektora.

### Ograničeni prstenovi

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Ovaj primjer je jedini proizvođač i potrošač.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Potpuna izvedbena verzija dostupna je u `examples/queue_basic.rs` (istovremeno pokazuje prekomadanje s jednim slотom i segmentne kolege).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` kreiraju red s logičkim kapacitetom `cap`.

`SpscRing` i `LazySpscRing` pružaju `unsafe push_batch` i `unsafe pop_batch`; `MpscRing` pruža `unsafe pop_batch` (pozivatelj mora biti jedini potrošač). `unsafe pop_batch_mapped` za SPSC i dalje pomakne kursor potrošača pri paniku u zatvoru, a već izvučeni slотоvi neće biti ponovno očitani; zatvor za mapiranje ne smije pozvati isti prsten. `LazySpscRing` ne dodjeljuje polje slотовa prije prvog zapisa; `is_allocated` izvještava o tom stanju.

`MpscRing` i `MpmcRing` dijele interni prsten karika `TurnRing`; karika određuje poziciju slота, element se objavljuje žigom slота u `Release` uz asimetrične brijegove (lakši brijeg za proizvođača, teži za stranu zaustavljanja), u paru s detekcijom prazne kolege selektora; potrošačka strana `MpscRing` piše samo u vlastitu keš-riječ, bez CAS-a.

### Prenos jednog slota i segmentirani redovi

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Ovaj primjer je jedini proizvođač i potrošač.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ne primaju kapacitet, logički kapacitet fiksiran je na 1, stanje i slotovi inline u strukturi.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` stvaraju kolegu bez granice. `push` ne vraća neuspjeh, ali je `unsafe`; pozivatelj mora biti jedini proizvođač. `try_pop` također zahtijeva jedinstvenog potrošača. `trim_spare` oslobađa blokove u rezervnom bazenu i vraća broj oslobađenih.

### Buđenje, povlačenje i stajanje

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pošiljalac: vraća true ako je cilj već budan, bez poziva sustava; ako tuđe buđenje još nije završeno sam pokreće poziv sustava
let already_awake = flag.mark_notified();
// Petlja cilja: objavljuje IDLE, vraća postoji li buđenje koje se natječe s uspavavanjem
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Potpuna izvedbena verzija dostupna je u `examples/wake_backoff.rs`.

`new` za `AwakeFlag` vraća stanje `AWAKE`; `set_awake` briše neočekivane obavijesti, `reset_to_idle` objavljuje `IDLE` prije spavanja. `mark_notified` bilježi buđenje i izvještava treba li ovaj put poziv sustava: ako je cilj budan vraća istinu; samo `NOTIFIED` bit znači da poziv drugog pošiljaoca još traje, prvo ograničeni prsten prepusti čekajući da se uspostavi, ako se cilj prebacio na `AWAKE` smatra se da je isporučeno, ako je preuzimanje povučeno ponovno se preuzme i vraća laž, pozivatelj pokreće poziv sustava.

`BackoffCfg::new(spin_limit, yield_limit)` specificira proračun; `Backoff::new` koristi trenutnu globalnu konfiguraciju, `with_cfg` koristi eksplicitnu konfiguraciju, `with_profile` prima izvedene dubine prstena i prepustanja iz `HardwareProfile`, `for_selector_wait` za blokirano čekanje selektora. `spin`, `snooze`, `yield_now` napreduju niz, `is_done` izvještava iscrpljen proračun, `reset` ponovno počinje. `set_cfg` prekriva procesnu konfiguraciju, `active_cfg` vraća aktivnu konfiguraciju.

Modul `hio_queue::park` `wait`, `wait_timeout`, `wake_one`, `wake_all` operiraju na `AtomicU32`. `Doorbell` pruža `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` i `park_until`.

### Sirova sučelja redova

`RawQueue` definira `Item` i `IS_BOUNDED`, te pruža sljedeće metode:

- `unsafe try_push_ptr`: Pomakne jedan element iz pokazivača, kod uspjeha vlasništvo prelazi na red.
- `unsafe try_push`, `unsafe try_push_one`: ubacivanje po vrijednosti; pri neuspjehu vraća izvornu vrijednost; pozivatelj mora biti dopušten proizvođač te kolege. `try_push_one` detektira samo jednom: pun prsten odmah neuspješno, bez pokretanja backoff petlje punog prstena na blokirajućoj strani slanja; služi za asinkrono slanje i `try_send` koji sami upravljaju proračunom ponovnih pokušaja.
- `unsafe try_pop`, `unsafe try_pop_final`: izvlačenje elementa; pozivatelj mora biti dopušten potrošač te kolege; drugi služi za ponovnu provjeru u stazama čekanja i selekcije.
- `len`, `cap`, `is_empty`, `is_full`: Upit duljine i kapaciteta, `cap` za neograničene redove vraća `None`.

`RawSelectQueue` dodaje `Token` i `CLAIM_ON_SELECT`, te pruža:

- `unsafe try_select`: pokušava izabrati sljedeći čitljiv element i vraća token; kada je `CLAIM_ON_SELECT` true, istovremeno rezervira slот.
- `unsafe read_token`: Izvlači element prema tokenu.
- `unsafe drop_token`: Odbacuje nezabranjen zauzet token; zahtijeva se kad je `CLAIM_ON_SELECT` true.

`CLAIM_ON_SELECT` je true za `MpmcRing`, `OneMpmc`, `MpmcSeg` i `MpmcShardSeg`, a false za ostale implementacije.

`CachePad<T>` poravnava vrijednost na red u kešu; `CachePad::new` stvara instanciju, javno polje izravno nosi unutrašnju vrijednost.

### Međuprocesno čekanje

`OsSharedPark` implementira `wait_u32`, `wake_one` i `wake_all` iz `hio_trait::SharedPark`. macOS preko `dlsym` rešolvira `os_sync_wait_on_address`, Linux koristi `FUTEX_WAIT_BITSET` s monotonim satom za istek, Miri koristi tablicu unutar procesa; ostali sustavi vraćaju `Unsupported`. Tablica unutar procesa hashira adrese u koševe; `wake_one` budi cijeli koš, a ostali čekajući u košu ponovno provjeravaju svoje vrijednosti i ponovno se zaustavljaju – sudar adresa ne gubi budenje.

`ShmParkTable<BUCKET>` je tablica broja čekanja u zaglavlju zajedničkog područja; sadrži `magic`, `region_hash` i `wait_cnt_li`, a `init_in_place(region_hash)` završava inicijalizaciju. Svaka riječ u košu nosi rotirani epoch u gornjih 16 bitova i broj čekanja trenutnog epocha u donjih 16. Međuprocesno čekanje na Windowsu rotira 16 imenovanih semafora prema `epoch & 15`; različite adrese u istom košu ne mogu međusobno ukrasti budenje.

`ShmParkCtx::new(table, base_addr)` veže tablicu čekanja i baznu adresu mapiranja trenutnog procesa; `rel_offset` pretvara atomsku adresu u offset unutar mapiranja. Na Windowsu kontekst drži ručke imenovanih semafora otvorenih za međuprocesno čekanje; sve se zatvara `CloseHandle` pri destrukciji konteksta, bez trajnog procesnog keša.

### Zajednički prstenovi u memoriji i paginirane strukture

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

Potpuna izvedbena verzija dostupna je u `examples/shm_ring.rs`.

Adresa baze zajedničke memorije za `ShmSpscRing` i `ShmMpscRing` poravnana je barem na 128 bajtova; `ShmRingHdr`, `ShmProducerLine` i `ShmConsumerLine` nalaze se na pomakima 0, 128 i 256. Tip elemenata za oba prstena zahtijeva `Copy`; `ShmPagedSlab` zahtijeva `ShmPlain`, tj. `Copy` tip bez paddinga, bez pokazivača, kod kojeg su svi bitni obrasci vrijedni – skalarni tipovi i nizovi su implementirani. `usize` i `isize` koriste se s identičnom širinom riječi s obje strane; pri dijeljenju između arhitektura treba koristiti tipove fiksne širine.

Korisnička struktura s `#[repr(C)]` može se ručno implementirati ukoliko polja nemaju padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Polja su gusto raspoređena bez paddinga; svi bitni obrasci cijelobrojnih tipova su vrijedni.
unsafe impl ShmPlain for Row {}
```

Konstrukcija i vezanje:

- `required_byte_len(cap)` vraća točan broj bajtova.
- `init_in_slice` inicijalizira u pisanju slici.
- `unsafe init_raw` inicijalizira na sirovom pokazivaču mapiranja.
- `unsafe attach_raw` i `unsafe attach_shm` vezu na inicijalizirano mapiranje; `attach_shm` prima `hio_trait::ShmRegion`.

`ShmSpscRing` pruža `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` pruža `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC prsten izola stanje proizvođača i konzumenta, prikladan za korištenje jednim prstenom po PID radnog procesa. MPSC prsten pretpostavlja međusobno povjerenje proizvođača: ako proizvođač padne nakon što preuzme `tail` ali prije objavljivanja `slot.turn`, konzument će se zaustaviti na tom nedovršenom slota.

`ShmPagedSlab<T: ShmPlain>` dodjeljuje slotove unutar fiksne unaprijed mapirane regije i pruža `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` i `for_each_live`.

Ako closure u `update` doživi panic, slot se vraća u stanje `TAG_LIVE` iz prije ažuriranja; opterećenje nije izmijenjeno, a stari handle i dalje je valjan. Dodijeljeni slotovi popravljaju bit u bitmapu koji je zakašnjeli `free` pogrešno očistio.

Klizanje pisača tijekom `alloc` ili `update` ostavlja taj slot trajno u stanju pisanja: `free`, `update` i `try_read_snapshot` uvijek za njega završavaju s pogreškom, a slot se više ne dodjeljuje. Granica klizanja s strane prstena opisana je u dokumentaciji modula `src/shm_ring.rs`; slab stranu pokriva upravo ovaj stavak.

Stanje slotova označeno je pomoću `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` i `TAG_RETIRED`; nakon što generacija dostigne `SHM_GEN_MAX`, slot se trajno umirovljuje. `ShmHandle` grupira indeks stranice, indeks slota i generaciju, te pruža `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` i `from_u64`.

`ShmError` sadrži `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` i `SlabFull`. `ShmSlabHdr` je izvezena struktura zaglavlja slaba; struktura slotova nije izvezena.

## Detalji procjene performansi

${ ./bench/detail.md }
