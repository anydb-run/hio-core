# hio_chan

A hio csatornakönyvtára: egy egységes zárlatmentes sorolómag egyszerre blokkoló és aszinkron végpontokat biztosít.

A csatorna létrehozásakor statikus fajták rögzülnek; a végpontok nullamásolású irányváltást engedélyeznek. A felfüggesztés és ébresztés várócsomópontjai a future-ba vagy a hívó stackkeretébe ágyazhatók; a szokásos küldés-fogadás nem foglal heapmemóriát.

## Teljesítményértékelés

${ ./bench.md }

## Főbb jellemzők

- Stackba rögzített várócsomópont: a `SingleWait` a csatornamagban van beágyazva, a `WaitNode` közvetlenül a `RecvFut`, `SendFut` mezője; az aszinkron és a blokkoló felfüggesztés ugyanazt az állaggépet használja, a várakozási útvonal nem dobozolja be.
- Statikus fajták: a `spsc`, `mpsc`, `mpmc` fordítási időben választja meg a sorimplementációt, a termelő- és fogyasztói aritást, valamint a váróregistry-t; a `Single` és a `Multi` jelöli, hogy a fogantyúk klonálhatók és szálközi megoszthatók-e.
- Blokkoló és aszinkron végpontok kölcsönös elérhetősége: négy konstruktorkombináció lefed blokkoló, aszinkron és vegyes küldés-fogadást; az `into_async`, `into_blocking` közvetlenül áthozza a mag tulajdonjogát, nem másol adatot.
- Egyszeri atomos olvashat-írhat egyszeri csatorna: az `oneshot` a küldő és a fogadó saját kilépési jelzőivel határozza meg a mag tulajdonjogát; egy lezárt kör után a fogadó oldalon nincs atomos művelet; az `OneshotPool` újrahasznosítja a magokat a ismétlődő allokáció elkerülése érdekében.
- Lezárási közvetítés: a `NullQueue` nem viszi az üzeneteket, csak közvetíti, hogy minden küldő lezárta; a `CloseHandle` klonálható, az utolsó fogantyú felszabadításakor vagy explicit `close` esetén ébreszti a fogadót.
- Kompakt várócsoport: a `WaitGroup` a váróbitet, az őrszámot és a tulajdonosi számlálót egyetlen 64 bites atomi szóba csomagolja; a `guard` és az őr destruálása mindegyike egyetlen atomi frissítést hajt végre; az `InlineWaitGroup` közvetlenül beágyazható.
- Útválasztási prím: a `Select` bitmapmel legfeljebb 64 csatorna érkezési eseményét regisztrálja, a limit túllépése után igény szerint csatol túlfolyás-szót, blokkoló és aszinkron várakozást is támogat; ha az aktív slotok azonos típusúak, a teljes körös átvizsgálás egyetlen monomorfikus függvényben zajlik le. A `TypedSelect` a függvényjelzésben rögzíti a fogadó típusát, futásidőben a `Select`-tel megegyező körkörös útválasztást követ, a típusparaméterek pedig csak fordítási időben utasítják el az idegen típusú fogadókat; a `Multiplex` csatornánkénti súly szerint üríti ki az izomorf csatornákat.
- Ugyanazon szál csatornája: a `*_local_async` `!Send` végpontokat ad vissza; a fordító garantálja, hogy mindkét vég ugyanannak a szálnak marad, így a mag kikapcsolja az összes szálközi ébresztő korlátot.
- A felébresztési protokoll platform- és kapacitásalapú kiválasztása: a szálok közti végpontok létrehozásakor a protokollt a `barrier::light_barrier_free()` és a kapacitás határozza meg. Linuxon be van regisztrálva a gyorsított `membarrier`, Windowson a nagy kapacitású és korlátlan végpontok aszimmetrikus protokollt használnak („meleg útvonalon nulla hardverkeret + parkolási oldalon egyszeri, folyamat szintű frissítés"), a kis kapacitású (`cap <= ASYNC_SC_MAX_BOUND`, 256) végpontok és a többi platformon szimmetrikus SC marad; lásd `shared::async_sc_bounded`.
- Opcionális futtatóidejű integráció: az `rt` engedélyezésével az ugyanazon mag ébresztése 0 atomi LIFO sorbaállítást használ, a timeout a 4 KB-os időzítmánykereket újrahasznosítja, 1 Hz-es hookkal távolítja el a szegmentált sorok üres blokkjait.

## Feature-átkapcsolás

- Alapértelmezett összeállítás (üres funkciókészlet): csatornák, blokkoló és aszinkron végpontok, útválasztás, várócsoportok, egyszer használatos csatornák és zárási broadcast.
- `rt` (nem alapértelmezett): bevezeti a [hio_exec](https://docs.rs/hio_exec) könyvtárat; az aszinkron végpontokhoz hozzáadja a `send_timeout` és `recv_timeout` módszereket, valamint a `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` és az UI-felébresztési kaput.
- `spin-stats` (nem alapértelmezett): szál-szakosú választószámlálók (`spin_stat::Stats`, `take` és `record_*`), továbbá a `hio_queue/spin-stats` továbbítása; az útválasztó szálanként rögzíti a rés-felkeresések számát. Alapértelmezés szerint, kikapcsolva a számlálás terhe nulla.

A `rt` modul `pub(crate)`, tehát nem exportálható kifelé; engedélyezése után a crate gyökéren keresztül csak a `TrimSpare`-t teszi elérhetővé, az UI-ébresztőkaput pedig az `ui_wake` modul és a `ChanUiGate` exporton keresztül.

Az aszinkron végpontok nem függnek az `rt`-től: a `send`, `recv` zero-box future-t generál, a `send_with_timer`, `recv_with_timer` tetszőleges időzítő future-t fogad el.

## Fájlrendezés

- `src/lib.rs`: moduldeklarációk, végpont- és hibatípusok újrabemutatása, valamint a `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` egységes trait-ek.
- `src/error.rs`: csatorna-műveleti és timeout hibatípusok.
- `src/block_tx.rs`: blokkoló küldővégpontok `Tx`, `MTx` és `WeakTx`.
- `src/block_rx.rs`: blokkoló fogadóvégpontok `Rx`, `MRx`, `WeakRx` és iterátor nézetek.
- `src/async_tx.rs`: aszinkron küldővégpontok `AsyncTx`, `MAsyncTx` és zero-box küldő future `SendFut`.
- `src/async_rx.rs`: aszinkron fogadóvégpontok `AsyncRx`, `MAsyncRx` és zero-box fogadó future `RecvFut`.
- `src/local.rs`: ugyanazon szál végpontok `LocalTx`, `LocalRx` és `!Send` future-ek `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: egyetlen termelő egyetlen fogyasztó konstruktora, valamint `Ring`, `One`, `Seg` fajta-aliasok.
- `src/mpsc.rs`: több gyártós, egy fogyasztós konstruktorok, valamint a `Ring`, `One`, `Seg`, `SegFifo` és `Null` típusaliasok.
- `src/mpmc.rs`: több gyártós, több fogyasztós konstruktorok, valamint a `Ring`, `One`, `Seg`, `SegFifo` és `Null` típusaliasok.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statikus fajta-definíciók.
- `src/shared.rs`: `ChanShared` mag, 128 bájtos cache-sorral választja el a sort a hideg referenciaszámlálótól.
- `src/wait/`: váróregiszter (`WaitReg`), blokkoló csomópont (`BlockNode`), a jövőbe rögzíthető aszinkron csomópont (`WaitNode`) és beágyazott `SingleWait`.
- `src/wait_multi.rs`: több váró registry-ja `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` és `SelectRx`, aszinkron belépési ponttal és slot-megvalósítással.
- `src/typed.rs`: a `Select` azonos típusú burkolt típusa, a `TypedSelect` és a `TypedToken`, amelyek a típusparaméterekkel fordítási időben rögzítik a fogadó típusát.
- `src/sel_state.rs`: a `Select` és a `Multiplex` által közösen használt zárlatmentes érkezési bitmap és várakozási állapot.
- `src/mux.rs`: súlyozott tömbi ürítés `Multiplex`, `Mux` és `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: egyszeri csatorna `OneshotTx`, `OneshotRx` és magpool `OneshotPool`.
- `src/null.rs`: null buffer lezárási közvetítő sor `NullQueue` és `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` és `WaitGuard`.
- `src/stream.rs`: időzítő verseny segéde és újrahasznosítható `AsyncStream`, `AsyncSink` polling állapot.
- `src/rt.rs`: a `rt` feature alatti privát modul, amely a `TrimSpare`-t és az inaktív blokkok visszanyerésének hook-ját biztosítja; a crate gyökéren keresztül csak a `TrimSpare`-t exportálja.
- `src/ui_wake.rs`: az `rt` feature alatti, egyirányú UI-ébresztő kapu, a `ChanUiGate`, amely újrahasználja a [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) `SleepGate`-jét.
- `src/spin_stat.rs`: a `spin-stats` funkcióhoz tartozó szál-szakosú választószámláló modul (`Stats`, `take` és `record_*`).
- `examples/basic.rs`: blokkoló irányítás és blokkolóból aszinkronba konvertálás teljes demója.
- `examples/typed_select.rs`: azonos típusú csatornák `TypedSelect` blokkoló irányítási demója.
- `examples/mem_audit.rs`: üres csatornák tartós memóriahasználatának statisztikája, három ponton: konstrukció, egyetlen küldés és ürítés utáni allokációs események.

## Használat és interfész

Az alábbi teljes példa az `examples/basic.rs`-hez tartozik:

```rust
//! Vegyes blokkoló és aszinkron hio_chan demó, Select irányítás és rt timeout.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blokkoló MPSC és operációs rendszeri szálak közötti több csatornás Select.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blokkoló termelő -> aszinkron hio_exec fogadóvégpont, 4 KB-os időzítmánykerék timeout-nal.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

A demó két sort ad ki: `blocking select received: ["alpha", "beta"]` (a sorrend a két termelő szál időzítésétől függ) és `hybrid async value: 42`. A második szakasz az `rt` feature engedélyezését igényli.

### Konstruátorok

A `hio_chan::spsc`, `mpsc`, `mpmc` mindegyike az alábbi függvényeket exportálja:

- `bounded_block(cap)`: határolt gyűrű, blokkoló küldővégpont és blokkoló fogadóvégpont.
- `bounded_async(cap)`: határolt gyűrű, aszinkron küldővégpont és aszinkron fogadóvégpont.
- `bounded_block_async(cap)`: határolt gyűrű, blokkoló küldővégpont és aszinkron fogadóvégpont.
- `bounded_async_block(cap)`: határolt gyűrű, aszinkron küldővégpont és blokkoló fogadóvégpont.
- `one_block()`, `one_async()`: 1 kapacitású átadási sor.
- `unbounded_block()`, `unbounded_async()`: határolatlan szegmentált sor.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: a határolatlan szegmentált sor globális FIFO változata (`SegFifo`), jegyszámokkal garantálja a fogadási sorrendet minden termelő között, valamint fogantyú szálközi áthelyezése után is; az ár, hogy több termelő egyetlen jegycache-sort oszt. Az `mpmc` és az `mpsc` mindkettő kínál.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: az `spsc` és `mpsc` ugyanazon szál csatornái, `LocalTx` és `LocalRx` visszatérési értékek.
- Az `mpsc` és az `mpmc` emellett `null_block()`, `null_async()` is kínál: lezárási közvetítő csatorna, `CloseHandle` és fogadóvégpont visszatéréssel.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` és `new::<F, S, R>()`: egyedi `Flavor` alapján végpontot konstruál; a `build_sc` mindkét végén kényszeríti az ébresztési protokollt.

A konstruátorok végpont-párok alias-nevet adnak: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` és `AsyncBlockPair<F>`; az `spsc` és `mpsc` emellett szálbelső `LocalPair<F>`-t is kínál.

Az `mpsc::unbounded_block()`, `mpsc::unbounded_async()` és `mpsc::unbounded_local_async()` `Seg`-je termelőszál-alapú, sávokra osztott, határolatlan sor: ugyanabban a termelőszálban a küldés szigorúan FIFO, különböző termelők között nincs sorrendi garancia. A sávok szálra, nem a küldőfogantyúra osztottak, így egy `MTx`, `MAsyncTx` fogantyú másik szálra költöztetése után a fogantyú korábbi üzenetei később érkezhetnek, mint az új szál által kiküldöttek. Ha szálközi költöztetés után is biztosítani kell egy fogantyú sorrendjét, rögzítse a fogantyú egy szálra, vagy önmagában szinkronizálja a küldést.

Globális sorrendhez használja az `mpsc::unbounded_block_fifo()`-t vagy az `mpsc::unbounded_async_fifo()`-t (`SegFifo`): egyetlen jegyláncikket megőriz, a fogadó a küldési sorrendben látja mind a termelők üzeneteit, fogantyú szálközi áthelyezése után sem keveredik el; az ár, hogy minden termelő küldésénél ugyanarra a jegycache-sorra kell várni, a sávszélesség a termelők számával csökken. Ha a sávszélesség a fontos és elég a szálbelső sorrend, az alapértelmezett `Seg`-t használja.

Az `mpmc::unbounded_block()` és `mpmc::unbounded_async()` `Seg`-je szintén termelőszál-alapú: 16 független `MpmcSeg` sáv külön-külön szolgálja a több termelőt és több fogyasztót, a fogyasztók sávok között rotációsan olvasnak. Ugyanabban a termelőszálban FIFO, különböző termelők között nincs sorrend; a fogantyú szálközi áthelyezése hatása megegyezik az `mpsc`-sel. Egyszerű fogantyú szálközi sorrendhez vagy globális jegyszorrendhez az `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) használata javasolt, amely egyetlen `tail`/`head` láncra tér vissza; az ár, hogy minden szál ugyanarra a jegycache-sorra vár.

A két alapértelmezett `Seg` 16 sávja igény szerint települ, mindegyik csak 1 / 2 tartalék blokkot cache-el; üres csatorna tartós memóriahasználat kb. 1,2 KB (MPSC) és 0,9 KB (MPMC), egyetlen sávú `SegFifo` kb. 2,0 KB és 1,4 KB (`u64` terhelés). Használaton kívüli sáv nem foglal üzenetblokkot; minden termelősáv első küldésekor készül el a burkolat és az első blokk (`u64`-nél burkolat 512 bájt, blokk 2072 / 1024 bájt); a fogyasztók `used` bitmappal keresnek, egy termelő magas sávszámra esésekor is csak egy sávot ellenőriznek. Sok csatorna és kevés küldőszál esetén a `Ring` vagy `SegFifo` előnyösebb.

### Blokkoló végpontok

A `Tx` és `MTx` biztosít `try_send`, `send`, `send_timeout`, `send_batch` és `send_batch_vec` metódust; az `Rx` és `MRx` biztosít `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` és `iter` metódust.

Mindkét végponton elérhető a `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` állapotlekérdezés; az `into_async` aszinkron végponttá konvertál. A `MTx`, `MRx` `downgrade`-ja `WeakTx`, `WeakRx` gyenge fogantyút ad, a gyenge fogantyú nem hosszabbítja meg a csatorna élettartamát.

### Aszinkron végpontok

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` biztosít `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, valamint `send_with_timer` és `recv_with_timer` metódust. A `rt` engedélyezése után emellett `send_timeout`, `recv_timeout`, `bind_ui_wake` és `register_reclaim` is elérhető. A `MAsyncTx` és `MAsyncRx` `downgrade`-ja `WeakAsyncTx`-t ill. `WeakAsyncRx`-t ad; a gyenge referencia nem hosszabbítja meg a csatorna élettartamát.

`AsyncTx` és `AsyncRx` egyetlen várakozási rés nyilvántartását használja; a `send`, a `recv` és időzítéses változataik kizárólagosan veszik kölcsön a `&mut self` referenciát, ezért ugyanazon a végponton egyszerre csak egyetlen függő future lehet; az `MAsyncTx` és `MAsyncRx` több várakozó nyilvántartását használja, továbbra is `&self` referenciával, így párhuzamosan várakozhatnak.

`AsyncStream` és `AsyncSink` konstrukciójuk során kizárólagosan veszik kölcsön rendre az `AsyncRx`-et és az `AsyncTx`-et (`new(&mut rx)`, `new(&mut tx)`), és megőrzik a pollolások közötti future-állapotot, hogy a select-ciklus újra és újra pollolhassa a küldést és fogadást.

### Ugyanazon szál csatornája

Ha mindkét végpont ugyanazt a szálat használja, az ébresztési protokoll korlátjai pusztán költséget jelentenek. Az `spsc::bounded_local_async`, `mpsc::bounded_local_async` és hasonló konstruktorok `LocalTx`, `LocalRx`-t adnak vissza; a `PhantomData<Rc<()>>` miatt a végpontok és a `send`, `recv` által generált future-ek is `!Send`-ek, a fordító elutasítja a szálközi mozgatást, a mag emiatt kihagyja az `sc_fence`-et, a `light_barrier`-t és a parkoló oldali korlátot.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Ugyanazon szálban közvetlenül nemblokkolva küldhet és fogadhat, váltakozó használatakor soha nem fagg.
tx.try_send(1).expect("van hely");
assert_eq!(rx.try_recv().expect("a sorban van"), 1);

// Telt gyűrűnél a send future ébresztést regisztrál, és ugyanazon szál ellenséges végéből várja az eltávolítást.
let send_fut = tx.send(2);
drop(send_fut);
```

A `LocalTx` a `try_send`, `send`, `try_send_batch` és állapotlekérdezés, a `LocalRx` pedig a `try_recv`, `recv`, `try_recv_batch` és állapotlekérdezés műveleteket biztosítja. Az `mpsc` `LocalTx`-e ugyanazon szálban klonálható, az `spsc`-e nem.

Az ugyanazon szál végpontok nem kínálnak blokkoló küldés-fogadást, `into_blocking`-et, gyenge fogantyút, `Select` regisztrálást és `register_reclaim`-et: ezek az interfészek a magot másik szálnak adnák vagy szálközi határt vezetnének be, ami ütközik a korlátmentes premisszával.

### Ébresztési protokoll

A szálak közötti végpontoknál két Dekker-él-lezárási út létezik; konstrukciókor a platform és a kapacitás alapján az egyiket választják (`shared::async_sc` / `shared::async_sc_bounded`); a blokkoló és az aszinkron végpontok ugyanazt a szabályt követik, csak a vegyes konstrukció rögzíti a blokkoló végpontot az aszimmetrikus oldalra:

- Aszimmetrikus: a meleg útvonalon a termelő csak `light_barrier`-t hajt végre; ha Linuxon regisztrálva van a `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (vagy Windowson), az `compiler_fence`, azaz nulla hardveres korlát üzenetenként; a parkoló oldal egyszeri folyamat-szintű `heavy_barrier`-t fizet (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Szimmetrikus SC: mindkét vég a publikálás és a detektálás között `fence(SeqCst)`-t hajt végre, üzenetenként kb. 7,5 ns, de parkolásnál nem szükséges folyamat-szintű frissítés.

Az aszimmetrikus megoldás üzenetenként két fence-t spórol meg, az árát csak tényleges parkolásnál fizeti. Alacsony parkolási aránynál gyorsabb (átviteli teljesítményi forgatókönyvek: −25% −44%), de sűrű parkoláskor 1,5–1,6-szor lassabb (kapacitása 1-es ping-pong forma). Ezért a korlátos végpontok alapértéke: `cap <= ASYNC_SC_MAX_BOUND` (256) esetén SC, `cap > 256` és a korlátlan végpontok esetén a platform alapértékű aszimmetrikus protokoll; a `Multiplex` minden áramot saját kapacitása szerint választ oldalt. A `chan/rt_*_park` forgatókönyvek `_asym` összehasonlítási sorokkal, a `chan/rt_*_b100` forgatókönyvek `_sc` összehasonlítási sorokkal rendelkeznek, a `./tool/benchGuard.js` pedig ezek medián arányával biztosítja a szabály mindkét végét.

### Irányítás

`Select::new(mode)` választót hoz létre; az `add` egy `Result<usize, SelectError>`-t ad vissza, siker esetén a rés sorszámával; a `remove` törli a regisztrációt, az `active_cnt` pedig a regisztrált csatornák számát tartja nyilván. Ugyanaz a fogadó végpont legfeljebb egy rést foglalhat el a választóban; az egyetlen várakozójú (SPSC/MPSC) fogadó végpont egyszerre csak egyetlen választóhoz kapcsolódhat; bármelyik korlátozás megsértésekor `SelectError::AlreadySelected` hiba kerül visszaadásra, a meglévő kapcsolat változatlan marad. A több várakozójú (MPMC) fogadó végpontot több választó is megoszthatja. A választó legfeljebb `sel_state::SLOT_CAP` rést regisztrálhat; túllépés esetén az `add` a `SelectError::Full` hibát adja vissza; az elutasított `add` nem módosítja a készenléti bitképet, a regisztráció költsége pedig nem függ a már regisztrált csatornák számától.

Blokkoló várakozás: `try_select`, `select`, `select_timeout`; aszinkron várakozás: `select_async`, `select_with_timer`, a `select_timeout_async` az `rt` alatt időzítmánykereket használ. A `SelectMode` `Rr`, `Rand`, `Bias` értékei a több csatorna egyidejű készenléténél az átvizsgálási sorrendet határozzák meg.

A `SelectToken::slot_idx` a slot-számot adja, a `recv` a megfelelő fogadó végpontról veszi az üzenetet; ha a token nem fogyasztott és destruált, a foglalási slot felszabadul.

A `state` a választó és az egyes csatornák által megosztott `sel_state::SelState` objektumot adja vissza; más szálak ezzel figyelhetik a várakozási állapotot (`is_waiting_sc`), mivel maga a választó nem szálközi.

Több, azonos típusú vevő esetén használható a `TypedSelect`: az aláírásában rögzíti a vevő típusát, futás közben pedig `SelectMode::Rr` módban működő `Select`-ként viselkedik; a rés, a bitmező, az azonos típusú elemek bejárása és a felébresztési protokoll teljesen megegyezik. A típusparaméter kizárólag a fordítás idején utasítja el a különböző típusú vevőket. A felület megegyezik a `Select`-éval: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` mellett elérhető a `select_timeout_async` is. A `TypedToken::slot_idx` megadja a rést, a `recv(&R)` pedig lekéri az üzenetet.

Az alábbi demó az `examples/typed_select.rs`-hez tartozik:

```rust
//! Példa arra, hogyan használható a típus szerint rögzített `TypedSelect` az azonos típusú csatornák esetében.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` izomorf multi-stream multiplexert hoz létre; a `bounded_tx`, `bounded_tx_with_weight` csatlakoztatja a küldő végpontot és `MTx`-t ad vissza. Blokkoló ürítés: `try_recv`, `recv`, `recv_timeout`; aszinkron ürítés: `recv_async`, `recv_with_timer`, a `recv_timeout_async` az `rt` alatt időzítmánykereket használ. Csatornánként körönként maximum a súlynak megfelelő üzenetszám ürül ki, a `DEFAULT_WEIGHT` 128.

### Egyszeri csatornák

A `oneshot::channel()` egy `(OneshotTx, OneshotRx)` párost ad vissza. A küldő oldali `send(self, val)` csak egyszer hívható meg; a vevő oldalon a `try_recv`, `recv` és `recv_timeout` blokkolva olvas, közvetlenül `Future`-ként is használható, vagy a `recv_with_timer` segítségével aszinkronan várhat. Az `rt` engedélyezése után a `recv_timeout_async` és a `bind_ui_wake` is elérhető.

`OneshotPool::new(cap)` maximum `cap` magot cache-el; a `channel()` kivesz és a befejezés után visszaad; a következő kérések a cache-elt magokat használják először.

### Lezárási közvetítés

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle`-t és fogadó végpontot ad vissza.

A `CloseHandle` klónozható; a `tx_cnt` visszaadja a fennmaradó kezelők számát, a `close` pedig expliciten elfogyasztja a jelenlegi kezelőt; a küldő végpont kezelőjének `is_closed` metódusa megadja, hogy az összes fogadó végpont kilépett-e. Az utolsó kezelő felszabadításakor a fogadó végpont `recv` hívása lezárási hibával tér vissza.

### Várócsoportok

A `WaitGroup::new`, `with_data` és `with_threshold` várócsoportot hoz létre; a `guard` egy `WaitGuard` példányt ad vissza, amely destrukciókor eggyel csökkenti a számlálót; a `set_threshold` dinamikusan módosítja a felébresztési küszöböt; a `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` és `wait_async` lekérdezésre és várakozásra szolgál. Az `rt` engedélyezése után a `bind_ui_wake` is elérhető.

Az `InlineWaitGroup` konstans generikus küszöböt kap; biztosítja az `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` műveleteket; önmagában beágyazható strukturába.

### Memóriamérés

Az `examples/mem_audit.rs` számláló allokátort telepít; minden csatornatípusnál három pontossági fokkal nyomtatja a heap-allocációs eseményeket: konstrukció után, egyetlen üzenet küldése után, valamint ürítés után még tárolt tartalék blokkok.

```sh
cargo run -p hio_chan --example mem_audit
```

Az inline részeket külön `size_of`-val nyomtatja. A határolt gyűrűk és üzenetblokkok főként heap-részből állnak, a fogantyúk és a sáv-megosztási tömbök főként inline részből.

### Egységes műveletek és hibák

A `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` lehetővé teszi, hogy a generikus kód egyenletesen kezelje azonos típusú végpontokat.

A hibák művelet szerint: `TrySendErr`: `Full`, `Closed`; `SendErr`: minden fogadó végpont lezárt; `SendTimeoutErr`: `Timeout`, `Closed`; `TryRecvErr`: `Empty`, `Closed`; `RecvErr`: minden küldő végpont lezárt; `RecvTimeoutErr`: `Timeout`, `Closed`. Minden sikertelen küldési hiba `into_inner`-rel visszaadja az üzenetet.

## Teljesítménymérés – részletek

${ ./bench/detail.md }
