# hio_queue

Komponente za brezključne vrste med izvajanjem hio in skupni pomnilnik med procesi. Zagotavlja omejene kroge, prenos z zmogljivostjo 1, neomejene segmentirane vrste ter kroge in strančasto razporeditev (slab) na preslikavi skupnega pomnilnika. Strani za prebujanje ponujajo trostanjsko zastavico, topološko ozaveščeno odlašanje, čakanje na naslov znotraj procesa ter medprocesne futexe in gonila za wait-on-address.

Vrste same uporabljajo izključno atomske operacije; ustavljanje in prebujanje potekata preko sistemskih klicev platforme, na sistemih brez primitivov za čakanje na naslov pa se preklopi na tabelo košarov pogojevih spremenljivk znotraj procesa. Krog, enorejčna in segmentirana vrsta znotraj procesa se vse združijo v vmesnik `RawQueue`, zato izbiralec in logika čakanja ne potrebujejo razlikovanja med konkretnimi tipi vrst.

## Zmogljivostna ocena

${ ./bench.md }

## Ključne lastnosti

- Izolacija predpomnilniške vrstice: `CachePad` poravnava na velikost predpomnilniške vrstice ciljne arhitekture (x86_64, aarch64, arm64ec, powerpc64 = 128 B); kazalca proizvajalca in potrošnika sta na ločenih vrsticah, kar prepreči navidezno skupno uporabo.
- Omejeni obroči: polje rež v `SpscRing`, `MpscRing` in `MpmcRing` je razporejeno po logični kapaciteti; številke vozovk preskakujejo neuporabljene zaključne lege na vsakem krogu; proizvajalec na hitri poti ne bere kazalca potrošnika. `SpscRing` in `LazySpscRing` podpirata pošiljanje in izvlečenje po paketih, `MpscRing` podpira paketno izvlečenje; `LazySpscRing` pred prvim zapisom ne dodeli pomnilnika za reže.
- Enoredna izmenjava: `OneSpsc` uporablja eno režo in atomarno stanje besede, `OneMpsc` in `OneMpmc` uporabljata dve reži in vozovke; logična kapaciteta je fiksno 1, shranjevanje je vgrajeno (inline), brez dodelitve kopita.
- Segmentirane vrste: `SpscSeg`, `MpscSeg` in `MpmcSeg` nimajo zgornje meje zmogljivosti; sporočila so organizirana v bloke, prebrani bloki pa se vrnejo v rezervni sklad. V stabilnem stanju se dodeljevalnik ne kliče ponavljajoče.

  Vsaka reža v bloku ima stanja `WRITE`, `READ` in `DESTROY`; zadnji bralec prevzame in odstrani celoten blok.

  Proizvajalci s CAS prevzamejo številko vozovnice; proizvajalec, ki prevzame zadnjo prosto režo v bloku, pred zapisom vrednosti namesti naslednji blok, zato potrošnik pri iskanju naslednjega bloka ne bo preskočil že odstranjenega bloka.

  Potrošniki `MpscSeg` berejo samo že objavljene reže; potrošniki `MpmcSeg` najprej prevzamejo številko vozovnice, nato pa počakajo, da ustrezni proizvajalec vanjo zapiše vrednost.

  Neomejeni MPMC ponuja tudi `MpmcShardSeg`, razdeljen po nitih proizvajalcev: vsaka smer je neodvisna segmentirana vrsta z lastnim celotnim protokolom odstranjevanja. Proizvajalci in potrošniki se ne spopadajo več za isto vrstico številk vozovnic, potrošniki pa s bitovnim zemljevidom `used` pregledajo samo uporabljene smeri.

  Smeri se nameščajo po potrebi in vsaka hrani le majhno število rezervnih blokov; neuporabljene smeri ne dodeljujejo blokov sporočil.
- Zastavica prebujanja: `AwakeFlag` vzdržuje trostansko stanje `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` se takoj vrne, ko je cilj že buden; če je tuje prebujanje še v teku, najprej počaka, da se prevzem dokonča; ob razveljavitvi ponovno prevzame in sproži sistemski klic. `reset_to_idle` vrne prebujanje, ki se tekmuje s spanjem, da se prepreči izguba prebujanja.
- Združena miza za spanje: `SleepGate` združi stanje upravljanja, izpolnitev predpomnilniške vrstice in par `light_barrier` / `heavy_barrier` na enem mestu, skupno za izbirca, jedro runtime-a in UI zanko. Stanja so `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: po prevzemu najprej stoji na `PENDING`, ob uspešnem prebujanju postavi `SIGNALED`, ob neuspehu se vrne na `ARMED`; zato stran, ki vidi v-teku prevzem, počaka na njegovo dokončanje, namesto da nedokončano prebujanje obravnava kot obveščeno. `AwakeFlag` ob neuspešnem prebujanju razveljavi bit `NOTIFIED`, ponovni poskusi pa ne bodo ovirani s prejšnjo lastno oznako.
- Enkratni prenos: `oneshot` z enojnim `fetch_or` objavi vrednost in prebudi prejemnika, ki jo prevzame z enim samim branjem; asinhroni pobudniki so shranjeni inline, ponavljajoče preverjanje pa jih ne klonira večkrat. Podpira asinhrono preverjanje, neblokirni sprejem, preklic s strani prejemnika in zaprtje na podlagi drop.
- Odlašanje in parkiranje: `Backoff` in `BackoffCfg` napredujeta po dvojnem proračunu vrtenja in odstopa; privzete vrednosti se izberejo po arhitekturi in številu razpoložljivih CPU-jev, `set_cfg` lahko prepisuje globalno nastavitev. Modul `park` ponuja procesno `wait`, `wait_timeout`, `wake_one`, `wake_all` ter `Doorbell` s pariranimi asimetričnimi ogradami.
- Vmesnik surove vrste: `RawQueue` združuje pošiljanje, izvlečenje, dolžino in poizvedbo kapacitete; `RawSelectQueue` s `try_select` pridobi žeton, s `read_token` premakne elemente; MPMC izvedba prevzame režo v fazi izbire.
- Otišček postavitve glave skupnega pomnilnika se izračuna s lokalnim FNV-1a; skupni obroči in slab ne uporabljajo knjižnice za raščanje; `ihash` se uporablja samo za keš čakalne tabele poimenovanih semaforjev na Windowsu.
- Medprocesno čakanje: `OsSharedPark` implementira `SharedPark` iz [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); macOS uporablja `os_sync_wait_on_address`, Linux pa `FUTEX_WAIT_BITSET` in časovni prag monotone ure. `ShmParkTable` in `ShmParkCtx` postavita tabelo števila čakanj v preslikani skupni pomnilnik ter premike izračunata glede na osnovni naslov preslikave.
- Skupni pomnilniški obroči in slab: `ShmSpscRing` in `ShmMpscRing` notranje kazalnike izražata kot odmike bajtov od osnovnega naslova preslikave, kar omogoča pripne na različnih virtualnih naslovih v različnih procesih; `ShmPagedSlab` s fiksnimi stranicami, bitnim naborom in generacijskim seqlock omogoča branje posnetkov.

## Upravljanje lastnosti

- `default`: hkrati omogoči `std` in `shm`.
- `std`: obenem omogoči `hio_trait/std`, `thiserror?/std`, `libc` in (le za cilje Windows) `ihash`. Dodani so čakanje na naslov znotraj procesa in zvonček (`park`, `Doorbell`, `OsSharedPark`), enkratni prenos `oneshot`, pretvorba `ShmError` v `std::io::Error` ter konfiguracija odlašanja, prilagojena številu procesorjev; tabela čakanja na imenovane semafore v Windows uporablja `ihash`.
- `shm`: uvaja `thiserror`. Dodani so `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ter `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: obenem omogoči `std`. Dodana sta lokalno odlašanje za niti in števec branj `inflight` (`spin_stat::Stats`, `take` in `record_*`), s katerima orodja za merjenje lahko čakanje pripišejo določeni niti; števec izbiralca je v `hio_chan::spin_stat`. Privzeto je izklopljeno; po vklopu vsak korak odlašanja doda nekaj dodatnih navodil.

Ob izklopu `std` (`--no-default-features`) se celoten paket prevede z `#![no_std]` + `alloc`: krog znotraj procesa, enorejčne vrste, segmentirane vrste, `Backoff`, `AwakeFlag` ter `ShmParkTable`/`ShmParkCtx` ostanejo uporabni; faza oddajanja v odlašanju se zmanjša na `core::hint::spin_loop()`, zapornice pa uporabljajo čisto strojno `fence`. `park`, `Doorbell`, `OsSharedPark` in pretvorba v `std::io::Error` se odstranijo. Ob dodatnem izklopu `shm` se odstranijo še krogi skupnega pomnilnika, strančasta razporeditev skupnega pomnilnika, `ShmError` in odvisnost od `thiserror`; drevo odvisnosti nato ne vsebuje `std`, `libc` niti `windows-sys`.

## Postavitev datotek

Samo implementacije, ki se nanje sklicuje zunanja koda po poti, ohranijo `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); preostali moduli so zasebni, javni elementi pa so enotno izvoženi neposredno iz korena crate.

- `src/lib.rs`: deklaracije modulov, upravljanje lastnosti in javni izvozi.
- `src/raw.rs`: traita `RawQueue` in `RawSelectQueue`.
- `src/pad.rs`: ovitek `CachePad` za poravnavo na predpomnilniško vrstico.
- `src/lap.rs`: aritmetika vozovk in preslikava rež za omejene obroče.
- `src/heap.rs`: zmanjšanje obsega reciklaže kupčka pri glibc, da se `malloc_trim` ne sproži ob vsakem sproščanju.
- `src/shm_util.rs`: pripomočki za poravnavo, izračun razporeditve in preverjanje meja skupnega območja.
- `src/spsc_ring.rs`: omejen SPSC obroč in varianta s leno dodelitvijo.
- `src/mpsc_ring.rs`: omejen MPSC obroč.
- `src/mpmc_ring.rs`: omejen MPMC obroč.
- `src/turn_ring.rs`: krog številk vozovnic, ki ga skupno uporabljata `MpscRing` in `MpmcRing`; notranji tip, ki se ne izvaža navzven.
- `src/seg_spare.rs`: rezervni sklad blokov `SparePool` in protokol blokov `SpareBlock` za segmentirane vrste; notranja tipa.
- `src/one.rs`: SPSC, MPSC in MPMC vrste s kapaciteto 1.
- `src/seg_spsc.rs`: neomejena SPSC segmentirana vrsta.
- `src/seg_mpsc.rs`: neomejena MPSC segmentirana vrsta, enovita veriga vozovk, medproizvajalčevo globalno FIFO.
- `src/seg_shard.rs`: mehanizem smeri, ki ga skupno uporabljata razdeljeni vrsti MPSC in MPMC: predpomnjenje smeri za niti, tabela lenega nameščanja, tekma ob prvem nameščanju, odstranjevanje rezervnih blokov, pregledovanje bitovnega zemljevida in uničevanje (funkcionalnost `std`).
- `src/seg_mpsc_shard.rs`: razdeljena različica neomejenega MPSC po nitih proizvajalcev; vsaka smer je neodvisna `MpscSeg`, znotraj iste niti red FIFO, med nitmi neurejen (funkcionalnost `std`).
- `src/seg_mpmc.rs`: neomejena MPMC segmentirana vrsta, enovita veriga vozovk, medproizvajalčevo globalno FIFO.
- `src/seg_mpmc_shard.rs`: razdeljena različica neomejenega MPMC po nitih proizvajalcev; vsaka smer je neodvisna `MpmcSeg`, potrošniki pregledajo vse smeri; znotraj iste niti red FIFO, med nitmi neurejen (funkcionalnost `std`).
- `src/awake.rs`: trostanska zastavica prebujanja.
- `src/sleep_gate.rs`: spanja miza `SleepGate` s stanjem v-teku prevzema `PENDING`.
- `src/oneshot.rs`: enkratna enovrednostna izmenjava `OneshotTx`, `OneshotRx` in `oneshot` (`std` lastnost).
- `src/backoff.rs`: odlašanje z vrtenjem in odstopom.
- `src/park.rs`: procesno čakanje na naslov, prebujanje in zvonček (`std` lastnost).
- `src/barrier.rs`: pomnilniške zapornice na mejah prebujanja, razdeljene v štiri skupine.
  - Asimetrično parjenje: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Ko Linux registrira pospešeno `membarrier`, v toplej poti ni strojnih zapornic; Windows uporablja `compiler_fence` in hladno pot `FlushProcessWriteBuffers`; `light_barrier_free` poroča, ali je lokalna lahka polovica brez strojne zapornice, klicalec pa lahko na tej podlagi izbere med dveh protokolov.
  - Simetrično SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pomožni preizkusi po RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkirna zapornica: `park_fence`.
- `src/park_shared.rs`: medprocesni gonilnik `SharedPark` (`std` lastnost) in skupne čakalne tabele, uporabne brez `std`.
- `src/shm_ring.rs`: skupni pomnilniški SPSC in MPSC obroči (`shm` lastnost).
- `src/shm_slab.rs`: skupni pomnilniški slab s stranicami (`shm` lastnost).
- `src/spin_stat.rs`: lokalni števci za izogibanje v niti in števci za branje v teku (značilnost `spin-stats`).
- `src/error.rs`: `ShmError` (`shm` lastnost).

## Uporaba in vmesniki

Cikli, enorejčne in segmentirane vrste znotraj procesa vse implementirajo `hio_queue::RawQueue`. Metode za vstavljanje in odstranjevanje sta `unsafe`: klicalec mora zagotoviti, da ima vsaka vrsta le dovoljen število proizvajalcev in potrošnikov – SPSC en proizvajalec in en potrošnik, MPSC več proizvajalcev in en potrošnik, MPMC poljubno. `len`, `cap`, `is_empty` in `is_full` so kazalci samo za branje, ki jih je mogoče varno deliti. Oznamila `MultiProducer` in `MultiConsumer` označujeta vrsto, ki dopušča več proizvajalcev oziroma potrošnikov; kanali višje ravni na tej podlagi omejujejo kloniranje ročajev koncev. `LazySpscRing` implementira samo `RawQueue`; preostali omejeni cikli, enorejčne in segmentirane vrste implementirajo tudi `RawSelectQueue`, da jih selektor uporabi za dvofazno pridobivanje podatkov.

### Omejeni obroči

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// VARNOST: Ta primer ima edinega proizvajalca in edinega potrošnika.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Celotno delujočo različico najdete v `examples/queue_basic.rs` (prikazuje tako predajo prek enorejčnega kot segmentirano vrsto).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` ustvarijo vrsto z logično kapaciteto `cap`.

`SpscRing` in `LazySpscRing` ponujata `unsafe push_batch` in `unsafe pop_batch`; `MpscRing` ponuja `unsafe pop_batch` (klicalec mora biti edini potrošnik). `unsafe pop_batch_mapped` pri SPSC napreduje potrošniški kazalec tudi, ko preslikovalni zaporek konča s paniko; že odvzeti utori se ne bodo ponovno prebrali. Preslikovalni zaporek ne sme klicati istega cikla. `LazySpscRing` pred prvim zapisom ne dodeli polja utorov; `is_allocated` poroča o tem stanju.

`MpscRing` in `MpmcRing` skupaj uporabljata notranji cikel številk vozovnic `TurnRing`, ki na podlagi številk vozovnic določi položaj utorov; z oznako `Release` v utoru objavita element in uporabita asimetrični zapornici (lahka zapornica pri proizvajalcu, težka zapornica na parkirni strani), usklajeni z preizkusom prazne vrste pri selektorju; potrošniški konec `MpscRing` piše samo v lastno predpomnilniško besedo in ne izvaja CAS.

### Enoredna izmenjava in segmentirane vrste

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// VARNOST: Ta primer ima edinega proizvajalca in edinega potrošnika.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ne sprejemajo kapacitete; logična kapaciteta je fiksno 1, stanje in reže so vgrajene v strukturo.

`SpscSeg::new()`, `MpscSeg::new()` in `MpmcSeg::new()` ustvarijo neomejene vrste. `push` ne vrne napake, vendar je `unsafe`; klicalec mora biti edini proizvajalec. `try_pop` prav tako zahteva edinega potrošnika. `trim_spare` sprosti bloke iz rezervnega skladišča in vrne njihovo število.

### Prebujanje, odlašanje in parkiranje

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pošiljatelj: vrne true, ko je cilj že buden, brez sistema klica; če je v-teku prebujanje nedokončano, pošlje sistemski klic sam
let already_awake = flag.mark_notified();
// Ciljna zanka: objavi IDLE, vrne, ali obstaja prebujanje v konfliktu z njo
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Celotno delujočo različico najdete v `examples/wake_backoff.rs`.

`new` v `AwakeFlag` vrne stanje `AWAKE`; `set_awake` počisti čakajoča obvestila; `reset_to_idle` pred spanjem objavi `IDLE`. `mark_notified` zabeleži prebujanje in poroča, ali je tokratni sistemski klic nujen: ko je cilj buden, vrne pravo; ko je nastavljen samo bit `NOTIFIED`, pomeni, da je klic drugega pošiljatelja še v teku — najprej omejeno vrtenje z odstopom, dokler se dokonča; če cilj preide v `AWAKE`, se šteje kot dostavljeno; če pa se prevzem razveljavi, se ponovno prevzame in vrne napač, da poklicatelj sproži sistemski klic.

`BackoffCfg::new(spin_limit, yield_limit)` določi proračun; `Backoff::new` uporabi trenutno globalno nastavitev, `with_cfg` uporabi eksplicitno nastavitev, `with_profile` sprejme globine vrtenja in odstopa, izpeljane iz `HardwareProfile`; `for_selector_wait` služi za blokno čakanko izbiralca. `spin`, `snooze`, `yield_now` napredujejo zaporedje; `is_done` poroča o izčrpanosti proračuna; `reset` ponovno začne. `set_cfg` prepisuje procesno nastavitev; `active_cfg` vrne veljavno nastavitev.

`wait`, `wait_timeout`, `wake_one`, `wake_all` v modulu `hio_queue::park` delujejo na `AtomicU32`. `Doorbell` ponuja `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` in `park_until`.

### Vmesnik surove vrste

`RawQueue` določa `Item` in `IS_BOUNDED` ter ponuja naslednje metode:

- `unsafe try_push_ptr`: premakne element iz kazalca; ob uspehu se lastnost prenese v vrsto.
- `unsafe try_push` in `unsafe try_push_one`: vstavita po vrednosti in ob neuspehu vrneta prvotno vrednost; klicalec mora biti proizvajalec, ki ga vrsta dopušča. `try_push_one` preizkusi samo enkrat: ob polnem ciklu takoj neuspe in ne izvaja zaviranja pošiljatelja s počasnim zavijanjem ob polnem ciklu, kar omogoči asinhronemu pošiljanju in `try_send`, da sama upravlja proračun ponovnih poskusov.
- `unsafe try_pop` in `unsafe try_pop_final`: odstavita element; klicalec mora biti potrošnik, ki ga vrsta dopušča, druga metoda pa služi ponovnemu preverjanju v čakalni in selekcijski poti.
- `len`, `cap`, `is_empty`, `is_full`: poizvedba dolžine in kapacitete; `cap` neomejene vrste vrne `None`.

`RawSelectQueue` doda `Token` in `CLAIM_ON_SELECT` ter ponuja:

- `unsafe try_select`: poskusi izbrati naslednji berljiv element in vrne žeton; če je `CLAIM_ON_SELECT` true, hkrati rezervira utor.
- `unsafe read_token`: po žetonu odstrani element.
- `unsafe drop_token`: zavre neprebran žeton prevzete rež; potreben, ko je `CLAIM_ON_SELECT` pravo.

Pri `MpmcRing`, `OneMpmc`, `MpmcSeg` in `MpmcShardSeg` je `CLAIM_ON_SELECT` true, pri vseh drugih implementacijah pa false.

`CachePad<T>` poravna vrednost na mejo predpomnilniške vrstice; ustvari se s `CachePad::new`, javno polje pa neposredno nosi notranjo vrednost.

### Medprocesno čakanje

`OsSharedPark` implementira `wait_u32`, `wake_one` in `wake_all` iz `hio_trait::SharedPark`. macOS prek `dlsym` razrešuje `os_sync_wait_on_address`, Linux uporablja `FUTEX_WAIT_BITSET` in časovno mejo monotone ure, Miri pa tabelo znotraj procesa; drugi sistemi vrnejo `Unsupported`. Tabela znotraj procesa po heširanju naslovov razporedi vhode v vedra; `wake_one` zbudi celotno vedro, ostali čakajoči znotraj vedra pa po ponovni preveritvi lastnih vrednosti znova počakajo. Spopadi naslovov ne povzročijo izgube zbuditev.

`ShmParkTable<BUCKET>` je tabela števila čakanj na začetku skupnega območja, ki vsebuje `magic`, `region_hash` in `wait_cnt_li`; `init_in_place(region_hash)` dokonča inicializacijo. Vsaka beseda v vedru v zgornjih 16 bitih hrani menjavno epoho, v spodnjih 16 bitih pa število čakanj v tekoči epohi. Medprocesno čakanje na Windowsu se po `epoch & 15` izmenjuje med 16 imenovanimi semaforji; različni naslovi znotraj istega vedra si ne morejo izposoditi zbuditev.

`ShmParkCtx::new(table, base_addr)` poveže tabelo čakanj z osnovnim naslovom preslikave trenutnega procesa; `rel_offset` atomske naslove pretvori v odmike znotraj preslikave. Na Windowsu kontekst hrani ročaje imenovanih semaforjev, odprtih za medprocesno čakanje, in jih ob uničenju konteksta enotno zapre s `CloseHandle`; trajnih predpomnilnikov na ravni procesa ni več.

### Skupni pomnilniški obroči in slab s stranicami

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

Celotno delujočo različico najdete v `examples/shm_ring.rs`.

Bazišči skupnih območij za `ShmSpscRing` in `ShmMpscRing` morata biti poravnani vsaj na 128 bajtov; `ShmRingHdr`, `ShmProducerLine` in `ShmConsumerLine` se nahajajo pri pomikih 0, 128 oziroma 256. Elementna vrsta obeh krogov mora podpirati `Copy`; `ShmPagedSlab` zahteva `ShmPlain`, torej vrsto `Copy` brez polnila in kazalcev, pri kateri je poljuben bitni vzorec veljaven; skalarji in nizovi so že implementirani. `usize` in `isize` se uporabljata z enako širino besede na obeh straneh; pri skupni rabi med različnimi arhitekturama je treba uporabiti tipe s fiksno širino.

Lastne strukture z `#[repr(C)]` je mogoče samostojno implementirati, če polja ne vsebujejo polnila:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// VARNOST: Polja so tesno razporejena brez polnila, vsi bitni vzorci celih števil so veljavni.
unsafe impl ShmPlain for Row {}
```

Konstrukcija in pripne:

- `required_byte_len(cap)` vrne točno število bajtov.
- `init_in_slice` inicializira v zapestnem rezku.
- `unsafe init_raw` inicializira na sirovem kazalcu preslikave.
- `unsafe attach_raw` in `unsafe attach_shm` pripnejo na že inicializirano preslikavo; `attach_shm` sprejme `hio_trait::ShmRegion`.

`ShmSpscRing` ponuja `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` ponuja `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC obroč loči stanje proizvajalca in potrošnika, primeren je za en obroč na delavni proces (PID). MPSC obroč predpostavlja medproizvajalsko zaupanje: če proizvajalec po prevzemu `tail`, a pred objavo `slot.turn` pade, potrošnik ostane na nepopolnjeni reži.

`ShmPagedSlab<T: ShmPlain>` v predvnaprej preslikanem območju fiksne velikosti dodeljuje reže in zagotavlja `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ter `for_each_live`.

Če zapora v `update` sproži panic, se stanje reže obnovi na prejšnje `TAG_LIVE`, podatkovni del ostane nespremenjen in stari ročaj še velja. Za že dodeljene reže se popravijo biti v bitovnem zemljevidu, ki jih je zapoznel klic `free` napotično izbrisal.

Če pisalec odpove sredi `alloc` ali `update`, reja trajno ostane v stanju pisanja: klici `free`, `update` in `try_read_snapshot` z njo vedno ne uspejo, reja pa ne bo več dodeljena. Meje odpovedi na strani kroga so opisane v modulski dokumentaciji v `src/shm_ring.rs`; meje na strani slab so navedene v tej točki.

Stanja rež označujejo `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` in `TAG_RETIRED`; ko generacija doseže `SHM_GEN_MAX`, se reja trajno upokoji. `ShmHandle` združuje številko strani, številko reže in generacijo ter zagotavlja `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` in `from_u64`.

`ShmError` vsebuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` in `SlabFull`. `ShmSlabHdr` je javno izvožena struktura glave slab; struktura reže ni javno izvožena.

## Podrobnosti zmogljivostne ocene

${ ./bench/detail.md }
