# hio_queue

A hio futtató környezet zárolásmentes sorai és folyamatokon átívelő megosztott memóriakomponensei. Korlátos gyűrűket, 1-es kapacitású átadást, korlátlan szakaszolt sorokat, valamint megosztott memória-leképezésen alapuló gyűrűket és lapozott slabelemeket kínál. Az ébresztési oldal háromállapotú jelzőket, topológiatudó hátráltatást, folyamaton belüli címre várakozást, valamint folyamatokon átívelő futex- és wait-on-address-meghajtókat biztosít.

A sorok önmagukban kizárólag atomműveleteket használnak; a leállítást és az ébresztést platformfüggő rendszerhívások végzik, azon rendszereken pedig, amelyek nem rendelkeznek címre várakozási primitívummal, folyamaton belüli kondícióváltozók vödrös táblázatára váltanak. A folyamaton belüli gyűrűs, egysávos és szakaszolt sorok egységesen a `RawQueue` interfészen keresztül jelennek meg, így a kiválasztónak és a várakozási logikának nem kell megkülönböztetnie a konkrét sor típusait.

## Teljesítményértékelés

${ ./bench.md }

## Alapjellemzők

- Gyorsítótársor-izoláció: a `CachePad` a célarchitektúra gyorsítótársorának megfelelően igazodik (x86_64, aarch64, arm64ec és powerpc64 esetén 128 bájtra), így a termelői és fogyasztói mutatók különböző sorokban helyezkednek el, megelőzve a hamis megosztást.
- Korlátos gyűrűk: az `SpscRing`, `MpscRing` és `MpmcRing` sávtáblázatai a logikai kapacitás szerint vannak kialakítva; a jegyszámok átugorják az egyes körökben felhasználatlanul maradt utolsó pozíciókat, a termelő pedig a gyors úton nem olvassa le a fogyasztói mutatót. Az `SpscRing` és a `LazySpscRing` támogatja a tömeges betolást és kihúzást, az `MpscRing` pedig a tömeges kihúzást; a `LazySpscRing` az első írás előtt nem foglal le sávmemóriát.
- Egysávos átadás: a `OneSpsc` egyetlen sávot és atom állapotbajtot használ, míg a `OneMpsc` és a `OneMpmc` két sávot és jegyszámokat alkalmaz; a logikai kapacitás rögzítetten 1, a tárolás inline történik, és nem kerül allokálást halommemória.
- Szakaszolt sorok: az `SpscSeg`, `MpscSeg` és `MpmcSeg` kapacitása korlátlan; az üzenetek blokkokban vannak szervezve, a kiolvasott blokkok pedig tartalék-poolba kerülnek, így stabil állapotban nem kell újra és újra meghívni az allokatort.

  Minden blokkon belüli sávhoz `WRITE`, `READ` és `DESTROY` állapot tartozik; a teljes blokkot az utolsó olvasó szabadítja fel.

  A termelők CAS segítségével foglalják le a jegyszámokat; az a termelő, amely a blokk utolsó szabad sávját foglalja le, az érték megírása előtt beállítja a következő blokkot, így a fogyasztó a következő blokk keresésekor nem lép át egy már felszabadított blokkon.

  A `MpscSeg` fogyasztói csak a közzétett sávokat olvassák; az `MpmcSeg` fogyasztói előbb foglalják le a jegyszámot, majd megvárják, amíg a megfelelő termelő beírja az értéket.

  A korlátlan MPMC-hez létezik továbbá a termelői szálak szerint sávokra osztott `MpmcShardSeg` is: minden sáv egy önálló szakaszolt sor, amely a saját teljes felszabadítási protokollját őrzi, így a termelők és fogyasztók már nem versengenek ugyanazon jegyszámsorért, a fogyasztók pedig a `used` bitmező alapján csak az igénybevett sávokat vizsgálják meg.

  A sávok igény szerint kerülnek létrehozásra, és mindegyik csak kis számú tartalékblokkot tart gyorsítótárban; a fel nem használt sávokhoz nem allokálódnak üzenetblokkok.
- Ébresztési jelzők: az `AwakeFlag` három állapotot tart nyilván: `IDLE`, `NOTIFIED` és `AWAKE`; a `mark_notified` közvetlenül visszatér, ha a cél már éber, ha pedig észleli, hogy más ébresztése még folyamatban van, előbb megvárja a lefoglalás véglegesítését; visszavonás esetén újra lefoglal, majd rendszerhívást indít. A `reset_to_idle` visszatér az alvással versengő ébresztéshez, így nem vesznek el ébresztések.
- Egységes alvási kapu: a `SleepGate` egyetlen helyen egyesíti a kapu állapotát, a gyorsítótársor-töltést, valamint a `light_barrier` és `heavy_barrier` párosítását, hogy a kiválasztó, a futtató mag és a UI-ciklus egyaránt használhassa. Az állapotok: `IDLE`, `ARMED`, `PENDING` és `SIGNALED`; a lefoglalás után előbb `PENDING` állapotban marad, és csak sikeres ébresztés esetén állítódik `SIGNALED` állapotba, hiba esetén pedig visszaáll `ARMED` állapotba. Így aki folyamatban lévő lefoglalást lát, megvárja annak véglegesítését, ahelyett, hogy a még át nem adott ébresztést már bejelentettnek tekintené. Az `AwakeFlag` ébresztési hiba esetén visszavonja a `NOTIFIED` bitet, így az újrapróbálkozást már nem akadályozza a saját korábbi jelölése.
- Egyszeri átadás: a `oneshot` egyetlen `fetch_or` művelettel közzéteszi az értéket és elindítja az ébresztést, a fogadó fél pedig egyetlen olvasással átveheti; az aszinkron waker inline tárolódik, is
- Visszavonulás és parkolás: a `Backoff` és a `BackoffCfg` két szintű (pörgetés, terhelés átkötése) keretrendszerben halad előre, az alapértelmezett értékeket az architektúra és a rendelkezésre álló CPU-k száma alapján választják ki, a `set_cfg` pedig felülírhatja a globális konfigurációt. A `park` modul folyamatbeli `wait`, `wait_timeout`, `wake_one`, `wake_all` műveleteket, valamint a párosított aszimmetrikus gáthoz tartozó `Doorbell` szolgáltatást nyújt.
- Nyers sorinterfészek: a `RawQueue` egységesíti az elemek betolását, kiszedését, valamint a hossz- és kapacitáslekérdezést; a `RawSelectQueue` a `try_select` segítségével tokeneket szerez, a `read_token` pedig elmozdítja az elemeket; az MPMC-megvalósítás a kiválasztási szakaszban foglal helyet.
- A megosztott memória fejlécének elrendezési ujjlenyomatát helyi FNV-1a-val számítják ki; a megosztott gyűrű és a slab nem használ hash-könyvtárat. Az `ihash` kizárólag a Windows nevezett szemaforos várakozási táblázat gyorsítótárazásához használják.
- Folyamatok közötti várakozás: az `OsSharedPark` a [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) `SharedPark`-ját valósítja meg; macOS esetén az `os_sync_wait_on_address`, Linux esetén a `FUTEX_WAIT_BITSET` és a monotón óra lejárati ideje használatos. A `ShmParkTable` és a `ShmParkCtx` a várakozási számlálók táblázatát megosztott leképezésbe helyezi, és a leképezés alapcíméhez képest számítja ki az eltolásokat.
- Megosztott memóriagyűrűk és slab: az `ShmSpscRing` és az `ShmMpscRing` a belső mutatókat a leképezés alapcíméhez képesti bájt eltolásként képviseli, így különböző folyamatok különböző virtuális címein is csatolhatók. Az `ShmPagedSlab` rögzített lapokat, bitképet és generációs seqlockot használ pillanatképes olvasáshoz.

## Jellemzőkapcsolás

- `default`: a `std` és a `shm` jellemzőket egyszerre kapcsolja be.
- `std`: a `hio_trait/std`, a `thiserror?/std`, a `libc`, valamint (kizárólag Windows-célra) az `ihash` jellemzők bekapcsolásához is kötelezi. Új elemek: folyamatbeli cím szerinti várakozás és doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot` egyszeri átadás, `ShmError` és `std::io::Error` közti konvertálás, valamint CPU-számon alapuló visszakozási konfiguráció azonosítása; a Windows nevezett szemaforos várakozási táblázata az `ihash`-t használja.
- `shm`: Bevezetésre kerül a `thiserror`. Új elemek: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr`, valamint `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Egyúttal engedélyezésre kerül a `std`. Új elemek: helyi szálú hátrahúzódás, valamint inflight-olvasási számlálók (`spin_stat::Stats`, `take` és `record_*`), amelyek lehetővé teszik a mérőeszközök számára, hogy a várakozást a szálhoz rendeljék; a választószámlálók a `hio_chan::spin_stat` modulban találhatók. Alapértelmezés szerint ki vannak kapcsolva; bekapcsolásuk után minden hátrahúzódási lépés néhány további utasítást igényel.

Ha a `std` ki van kapcsolva (`--no-default-features`), a teljes csomag `#![no_std]` és `alloc` mellett kerül kompilálásra: a folyamaton belüli gyűrűk, az egyhelyes sorok, a szakaszos sorok, a `Backoff`, az `AwakeFlag`, valamint a `ShmParkTable`/`ShmParkCtx` továbbra is használhatók; a hátrahúzódás átengedési szakasza `core::hint::spin_loop()`-ra egyszerűsödik, a gátló pedig tiszta hardveres `fence`-et használ; a `park`, a `Doorbell`, az `OsSharedPark` és a `std::io::Error` konverziói eltávolításra kerülnek. Ha emellett a `shm` is ki van kapcsolva, a megosztott memóriagyűrűk, a megosztott memóriás slab-ek, a `ShmError` és a `thiserror` függőség is eltávolításra kerül; ilyenkor a függőségi fában nem szerepel a `std`, a `libc` és a `windows-sys`.

## Fájlok elrendezése

Csak a külsőleg elérési útvonalon hivatkozott implementációk tartják meg a `pub mod` kijelölést (`backoff`, `barrier`, `park`, `spin_stat`); a többi modul privát, a nyilvános elemeket pedig egységesen a crate gyökeréből exportálják laposan.

- `src/lib.rs`: Moduldeklarációk, feature-gátak és nyilvános exportok.
- `src/raw.rs`: A `RawQueue` és a `RawSelectQueue` trait-ek.
- `src/pad.rs`: A cache-vonalak igazítására szolgáló `CachePad` csomagoló.
- `src/lap.rs`: A korlátos gyűrű jegyszám-kezelése és slot-leképezése.
- `src/heap.rs`: A glibc alatti halom visszanyerésének tömörítése, hogy minden felszabadítás ne indítsa el újra a `malloc_trim`-et.
- `src/shm_util.rs`: Segédprogramok a megosztott terület igazításához, elrendezésének kiszámításához és a határok ellenőrzéséhez.
- `src/spsc_ring.rs`: Korlátos SPSC-gyűrűk és lusta allokációs változatok.
- `src/mpsc_ring.rs`: Korlátos MPSC-gyűrűk.
- `src/mpmc_ring.rs`: Korlátos MPMC-gyűrűk.
- `src/turn_ring.rs`: Az `MpscRing` és az `MpmcRing` által közösen használt jegyszám-gyűrű; belső típus, nem kerül exportálásra.
- `src/seg_spare.rs`: A szakaszos sorok tartalékblokk-készlete, a `SparePool`, valamint a blokkprotokoll, a `SpareBlock`; belső típusok.
- `src/one.rs`: 1-es kapacitású SPSC-, MPSC- és MPMC-sorok.
- `src/seg_spsc.rs`: Korlátlan SPSC szakaszos sor.
- `src/seg_mpsc.rs`: Korlátlan MPSC szakaszos sor, egyetlen jegyszámlánccal, a termelők között globális FIFO-val.
- `src/seg_shard.rs`: Az MPSC és az MPMC különvált sorai által közösen használt sávos mechanizmus: szál-specifikus sávtároló, lusta táblabeépítés, első beépítési versengés, tartalékblokk-visszanyerés, bitképernyő-keresés és megsemmisítés (`std` feature).
- `src/seg_mpsc_shard.rs`: A korlátlan MPSC termelőszálak szerinti sávokra osztott változata; minden sávhoz tartozik egy külön `MpscSeg`, ugyanazon a szálon belül FIFO, a szálak között rendezetlen (`std` feature).
- `src/seg_mpmc.rs`: Korlátlan MPMC szakaszos sor, egyetlen jegyszámlánccal, a termelők között globális FIFO-val.
- `src/seg_mpmc_shard.rs`: A korlátlan MPMC termelőszálak szerinti sávokra osztott változata; minden sávhoz tartozik egy külön `MpmcSeg`, a fogyasztók az összes sávot végigvizsgálják; ugyanazon a szálon belül FIFO, a szálak között rendezetlen (`std` feature).
- `src/awake.rs`: Háromállású ébresztési jelző.
- `src/sleep_gate.rs`: Alvási kapu, a `SleepGate`, beleértve a folyamatban lévő átvétel állapotát, a `PENDING`-et.
- `src/oneshot.rs`: Egyszeri, egyetlen érték átadása: `OneshotTx`, `OneshotRx` és `oneshot` (`std` feature).
- `src/backoff.rs`: Forogva várakozó és átengedő hátrahúzódás.
- `src/park.rs`: Folyamaton belüli cím szerinti várakozás, ébresztés és csengőhívás (`std` feature).
- `src/barrier.rs`: Az ébresztési határokat biztosító memóriagátlók, négy csoportba rendezve.
  - Aszimmetrikus párosítás: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linuxon az expedited `membarrier` regisztrálásakor a forró úton nincs hardveres gátló, Windowson pedig `compiler_fence` és a hideg úton `FlushProcessWriteBuffers` használata történik; a `light_barrier_free` jelzi, hogy a helyi könnyű félúton van-e szükség hardveres gátlóra, így a hívó fél választhat a két protokoll közül.
  - Szimmetrikus SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW utáni vizsgálati segédprogramok: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Parkolási gátló: `park_fence`.
- `src/park_shared.rs`: Folyamatok közötti `SharedPark` meghajtó (`std` feature), valamint a `std` nélkül is használható megosztott várakozási táblázat.
- `src/shm_ring.rs`: Megosztott memóriás SPSC- és MPSC-gyűrűk (`shm` feature).
- `src/shm_slab.rs`: Megosztott memóriás lapozott slab (`shm` feature).
- `src/spin_stat.rs`: Helyi szálú hátrahúzódás és inflight-olvasási számlálók (`spin-stats` feature).
- `src/error.rs`: `ShmError` (`shm` feature).

## Használat és interfészek

A folyamaton belüli gyűrűk, egysávos és szakaszos sorok egyaránt megvalósítják a `hio_queue::RawQueue` interfészt. A betolási és kivezetési végpontok módszerei `unsafe`: a hívónak garantálnia kell, hogy minden sorhoz csak az engedélyezett számú gyártó és fogyasztó tartozzon – SPSC esetén egy gyártó és egy fogyasztó, MPSC esetén több gyártó és egy fogyasztó, MPMC esetén tetszőleges számú. A `len`, `cap`, `is_empty` és `is_full` csak olvasható kurzorok, amelyek biztonságosan megoszthatók. A `MultiProducer` és a `MultiConsumer` jelölők arra utalnak, hogy a sor több gyártót vagy fogyasztót engedélyez; a magasabb szintű csatornák ezek alapján korlátozzák a végponti kezelők klónozását. A `LazySpscRing` kizárólag a `RawQueue` interfészt valósítja meg; a többi korlátozott gyűrű, egysávos és szakaszos sor a `RawSelectQueue` interfészt is megvalósítja, hogy a kiválasztó kétlépcsős adatlekérdezést végezzen.

### Korlátozott gyűrű

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// BIZTONSÁG: Ez a példa egyetlen gyártót és fogyasztót használ.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

A teljes, futtatható változat az `examples/queue_basic.rs` fájlban található (az egysávos átadást és a szakaszos sorokat is bemutatja).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` és `MpmcRing::new(cap)` logikai kapacitású, `cap` értékű sorokat hoz létre.

A `SpscRing` és a `LazySpscRing` biztosít `unsafe push_batch` és `unsafe pop_batch` műveleteket, a `MpscRing` pedig `unsafe pop_batch`-t kínál (a hívónak a sor egyetlen fogyasztójának kell lennie). Az SPSC `unsafe pop_batch_mapped` művelete akkor is előreviszi a fogyasztói kurzort, ha a leképezési zárában panic történik; az így kinyert rekeszeket nem olvassák újra. A leképezési zár nem hívhatja vissza ugyanazt a gyűrűt. A `LazySpscRing` az első írás előtt nem foglal rekeszsort, az `is_allocated` jelzi ezt az állapotot.

A `MpscRing` és a `MpmcRing` közös belső jegygyűrűt, a `TurnRing`-et használ; a jegyszám alapján azonosítják a rekeszeket. Az elemeket `Release` rekeszpecséttel teszik közzé, aszimmetrikus gátakkal (a termelőkön könnyű gát, a várakozókon nehéz gát), amely párosul a kiválasztó üres sor-ellenőrzésével. A `MpscRing` fogyasztói oldala csak a saját gyorsítótár-szavába ír, CAS-t nem végez.

### Egyrekeszes átadás és szegmentált sorok

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// BIZTONSÁG: Ez a példa egyetlen termelőt és fogyasztót használ.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

Az `OneSpsc::new()`, `OneMpsc::new()` és `OneMpmc::new()` nem fogad kapacitást; a logikai kapacitás rögzített, 1, az állapot és a rekesz a struktúrában van beágyazva.

Az `SpscSeg::new()`, az `MpscSeg::new()` és az `MpmcSeg::new()` korlátlan sorokat hoz létre. A `push` nem jelez hibát, de `unsafe`; a hívónak az egyetlen producernek kell lennie. A `try_pop` szintén egyetlen fogyasztót követel meg. A `trim_spare` felszabadítja a tartalékpool blokkjait, és visszaadja azok számát.

### Ébresztés, hátrahúzódás és leállás

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Küldő: ha a cél már éber, true-t ad vissza, és nincs szükség rendszerhívásra; ha az útközbeni ébresztés még nem rendeződött, maga kezdeményezi a rendszerhívást.
let already_awake = flag.mark_notified();
// Célciklus: IDLE-t publikál, és visszaadja, hogy van-e vele versengő ébresztés.
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

A teljes, futtatható verzió az `examples/wake_backoff.rs` fájlban található.

Az `AwakeFlag` `new` metódusa az `AWAKE` állapotot adja vissza; a `set_awake` törli a feldolgozásra váró értesítéseket, a `reset_to_idle` pedig `IDLE`-t publikál lefekvés előtt. A `mark_notified` rögzíti az ébresztést, és jelzi, hogy szükség volt-e rendszerhívásra: ha a cél éber, true-t ad vissza; ha csak a `NOTIFIED` bit áll be, az azt jelenti, hogy egy másik küldő rendszerhívása még útközben van – előbb korlátozott ideig pörög, hogy átengedje a várakozást annak befejezéséig; ha a cél `AWAKE` állapotba kerül, az értesítést kézbesítettnek tekinti; ha pedig visszavonják az igénylést, újra igényli, és false-t ad vissza, így a hívó kezdeményezheti a rendszerhívást.

A `BackoffCfg::new(spin_limit, yield_limit)` meghatározza a keretet; a `Backoff::new` a jelenlegi globális konfigurációt használja, a `with_cfg` egy explicit konfigurációt, a `with_profile` pedig egy `HardwareProfile` alapján meghatározott pörgetési és átengedési mélységet fogad el. A `for_selector_wait` a szelektor blokkoló várakozásához szolgál. A `spin`, a `snooze` és a `yield_now` viszi előre a sorozatot, az `is_done` jelzi a keret kimerülését, a `reset` pedig újraindítja. A `set_cfg` felülírja a folyamatszintű konfigurációt, az `active_cfg` pedig visszaadja az érvényes konfigurációt.

A `hio_queue::park` modul `wait`, `wait_timeout`, `wake_one` és `wake_all` műveletei `AtomicU32`-t kezelnek. A `Doorbell` az `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` és `park_until` műveleteket biztosítja.

### Alapvető sorinterfészek

A `RawQueue` definiálja az `Item`-et és az `IS_BOUNDED`-et, valamint a következő metódusokat biztosítja:

- `unsafe try_push_ptr`: egy elemet mozgat el a pointerből, siker esetén a tulajdonjoga a sornak adódik.
- `unsafe try_push` és `unsafe try_push_one`: értékként betolja egy elemet, kudarc esetén visszaadja az eredeti értéket; a hívónak a sor által engedélyezett producernek kell lennie. A `try_push_one` csak egyszer próbál: ha a gyűrű tele, azonnal kudarcot vall, nem hajtja végre a blokkoló küldő fél teljes gyűrűi türelmi pörgését, így az aszinkron küldés és a `try_send` saját maga kezeli az újrapróbálkozási keretét.
- `unsafe try_pop` és `unsafe try_pop_final`: kivételez egy elemet; a hívónak a sor által engedélyezett fogyasztónak kell lennie, az utóbbi a várakozási és a választási útvonal újbóli ellenőrzésére szolgál.
- `len`, `cap`, `is_empty`, `is_full`: lekérdezi a hosszt és a kapacitást; a korlátlan soroknál a `cap` a `None`-t adja vissza.

A `RawSelectQueue` hozzáadja a `Token`-t és a `CLAIM_ON_SELECT`-et, valamint a következőket biztosítja:

- `unsafe try_select`: megpróbálja kiválasztani a következő olvasható elemet, és visszaadja annak tokenjét; ha a `CLAIM_ON_SELECT` igaz, egyúttal le is foglalja a helyet.
- `unsafe read_token`: a token alapján eltávolít egy elemet.
- `unsafe drop_token`: eldobja a még be nem olvasott, helyet foglaló tokeneket; akkor kell meghívni, ha a `CLAIM_ON_SELECT` értéke true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` és `MpmcShardSeg` esetén a `CLAIM_ON_SELECT` értéke true, a többi implementációnál false.

`CachePad<T>` cache sorra igazítja az értékeket; a `CachePad::new` konstruktorral hozható létre, nyilvános mezői közvetlenül tartalmazzák a belső értéket.

### Folyamatokon átívelő várakozás

`OsSharedPark` implementálja a `hio_trait::SharedPark` `wait_u32`, `wake_one` és `wake_all` metódusait. macOS esetén a `dlsym` segítségével oldja fel az `os_sync_wait_on_address` szimbólumot; Linuxon a `FUTEX_WAIT_BITSET` opciót és a monotón óra végpontját használja; Miri pedig folyamatbeli táblázatot alkalmaz. A többi rendszer `Unsupported` értéket ad vissza. A folyamatbeli táblázat címek szerint hashelve osztja a kosarakba; a `wake_one` egy egész kosarat ébreszt fel, a benne várakozó többi fél az értékeinek újbóli ellenőrzése után ismét várakozásba vonul; ütköző címeknél sem marad felébresztés figyelmen kívül.

`ShmParkTable<BUCKET>` a megosztott terület elején található várakozásszámláló-táblázat, amely `magic`, `region_hash` és `wait_cnt_li` mezőket tartalmaz; az `init_in_place(region_hash)` végzi el az inicializálást. Minden kosár szavának felső 16 bitje a váltakozó epochot, alsó 16 bitje az aktuális epoch várakozásszámát tartalmazza. Windowson a folyamatokon átívelő várakozás az `epoch & 15` alapján váltakoztatja a 16 névvel ellátott eseménytárgyat; ugyanabban a kosárban lévő különböző címek nem lopják el egymás felébresztését.

`ShmParkCtx::new(table, base_addr)` a várakozási táblázatot a jelenlegi folyamat leképezési alcíméhez köti; a `rel_offset` az atomi címet a leképezés belső eltolására alakítja át. Windowson a kontextus megőrzi a folyamatokon átívelő várakozáshoz megnyitott névvel ellátott eseménytárgyak kezelőit; a kontextus destruktora egységesen meghívja rajtuk a `CloseHandle` függvényt, így nem létezik folyamat-szintű, tartós gyorsítótárazás.

### Megosztott memóriájú gyűrűk és lapozási struktúrák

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

A teljes, futtatható verzió a `examples/shm_ring.rs` fájlban található.

A `ShmSpscRing` és `ShmMpscRing` megosztott területeinek alcíme legalább 128 bájtra van igazítva; a `ShmRingHdr`, `ShmProducerLine` és `ShmConsumerLine` rendre 0, 128 és 256 eltolásnál helyezkedik el. Mindkét gyűrű elemtípusának a `Copy` traitet kell megvalósítania; a `ShmPagedSlab` a `ShmPlain` traitet követeli meg, vagyis olyan `Copy` típust, amely nem tartalmaz paddinget vagy mutatót, és amelynek bármely bitmintája érvényes – skalárok és tömbök esetén ez már megvalósult. Az `usize` és `isize` mindkét oldalon azonos szószélességgel használható; architektúrákon átívelő megosztás esetén rögzített szélességű típusra kell váltani.

`#[repr(C)]` attribútummal definiált egyéni struktúrák saját maguk is megvalósíthatják ezt, feltéve, hogy mezőik között nincs padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: A mezők szorosan, padding nélkül helyezkednek el; az egész számok összes bitmintája érvényes.
unsafe impl ShmPlain for Row {}
```

Létrehozás és csatolás:

- `required_byte_len(cap)` pontosan a szükséges bájtszámot adja vissza.
- `init_in_slice` egy írható szeleten belül végzi el az inicializálást.
- `unsafe init_raw` egy nyers leképezési mutatóon belül végzi el az inicializálást.
- `unsafe attach_raw` és `unsafe attach_shm` már inicializált leképezéshez csatol; az `attach_shm` egy `hio_trait::ShmRegion` értéket fogad el.

A `ShmSpscRing` a következő metódusokat biztosítja: `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` és `cap`. A `ShmMpscRing` a következőket biztosítja: `try_push`, `try_pop`, `len`, `is_empty` és `cap`.

A SPSC-gyűrű elkülöníti a termelő és a fogyasztó állapotát, ezért alkalmas arra, hogy minden munkafolyamat saját PID-je alapján egy-egy gyűrűt használjon. Az MPSC-gyűrű feltételezi, hogy a termelők megbíznak egymásban: ha egy termelő a `tail` elfoglalása után, de a `slot.turn` közzététele előtt összeomlik, a fogyasztó azon a befejezetlen résen torpan meg.

A `ShmPagedSlab<T: ShmPlain>` előre leképezett, rögzített területen foglal le részeket; a következő metódusokat biztosítja: `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` és `for_each_live`.

Ha az `update` zárlata pánikol, a rész visszaáll a frissítés előtti `TAG_LIVE` állapotára; a terhelés nem módosul, a régi kezelő pedig továbbra is érvényes. A már lefoglalt részeknél a késedelmes `free` által tévesen kitisztított bitmezőket is helyreállítja.

Ha az író fél az `alloc` vagy `update` közben összeomlik, az adott rész tartósan írási állapotban marad: a `free`, az `update` és a `try_read_snapshot` egyaránt sikertelenül jár vele, és többé nem foglalható le. A gyűrű oldalának összeomlási határait a `src/shm_ring.rs` moduldokumentációja ismerteti; a slab oldalénál ezt a bekezdés tartalmazza.

A részek állapotát a `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` és `TAG_RETIRED` jelöli; ha az évszám eléri a `SHM_GEN_MAX` értéket, a rész véglegesen visszavonul. A `ShmHandle` oldalszámot, részszámot és évszámot csomagol egybe, és a következő metódusokat biztosítja: `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` és `from_u64`.

A `ShmError` a következő hibákat tartalmazza: `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` és `SlabFull`. A `ShmSlabHdr` a kifelé exportált slab-fej struktúra; a részek struktúrái nincsenek kifelé exportálva.

## Teljesítményteszt részletei

${ ./bench/detail.md }
