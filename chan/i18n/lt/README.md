# hio_chan

hio kanalų biblioteka: tas pats besavarčių eilučių branduolys vienu metu teikia blokuojančius ir asinchroninius baiginius.

Kanalo kūrimo metu nustatoma statinė rūšis, baiginius galima persiorientuoti be kopijavimo. Stabdymo ir budinimo laukimo mazgai fiksuojami būsimajame arba kviečiančiojo steko rėme, įprastas siuntimas ir gavimas krūtinės atminties nepriskiria.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Stekui fiksuoti laukimo mazgai: `SingleWait` įterpiama į kanalo branduolį, `WaitNode` tiesiogiai yra `RecvFut` ir `SendFut` laukas, asinchroninis ir blokuojamasis stabymas dalinasi ta pačia būsenų mašina, laukimo kelias nepakuojamas.
- Statinės rūšys: `spsc`, `mpsc`, `mpmc` kompiliavimo metu parenka eilutės realizaciją, gamybos ir vartojimo kardinalumą bei laukimo registrą; `Single` ir `Multi` žymi, ar rankeną galima kopijuoti ir bendrinti tarp gijų.
- Blokuojančių ir asinchroninių baiginių sąveika: keturios konstitucijos kombinacijos apima blokuojantį, asinchroninį ir mišrų siuntimą/gavimą; `into_async` ir `into_blocking` tiesiogiai perduoda branduolio nuosavybę, duomenų nekopijuoja.
- Vieno atominių skaitymo/rašymo veiksmo vienkartinis kanalas: `oneshot` naudodamas siuntėjo ir gavėjo išeities žymeklius nustato branduolio priklausymą, baigto rato gavėjo pusėje atominių veiksmų nėra; `OneshotPool` kartotinai naudoja branduolius, kad išvengtų pakartotinų priskyrimų.
- Uždarymo skelbimas: `NullQueue` žinučių neturi, tik skelbia, kad visi siuntėjai uždaryti; `CloseHandle` galima kopijuoti, paleidus paskutinę rankeną arba eksplicitiškai `close` budinami gavėjai.
- Kompakti laukimo grupė: `WaitGroup` laukimo bitus, sargų skaičių ir savininkų skaitiklį sugdeda į vieną 64 bitų atominį žodį, `guard` ir sargo destrukcija atitinkamai vykdo po vieną atominių atnaujinimą; `InlineWaitGroup` galima tiesiogiai įterpti.
- Maršrutavimo pirminis vienetas: `Select` bitų žemėlapiu registruoja iki 64 kanalų atvykimo įvykius, viršijus limitą pagal poreikį prijungia perkėlimo žodžius, palaiko blokuojantį ir asinchroninį laukimą; kai aktyvūs lizdai to paties tipo, visas raundas skenavimas baigiamas monomorfinėje funkcijoje. `TypedSelect` parašyme fiksuoja gavėjo tipą, vykdomojo laiko eigoje eina tuo pačiu `Select` apvaliojo maršrutavimo būdu, tik tipų parametru kompiliavimo etape atmeta kitokio tipo gavėjus; `Multiplex` pagal kiekvieno kanalo svorį ištuština izomorfinius kanalus.
- To paties gijos kanalai: `*_local_async` grąžina `!Send` baiginius, kompiliatorius užtikrina, kad abi pusės lieka toje pačioje gijoje, todėl branduolis išjungia visus tarpbranduolinius budinimo tvarslus.
- Pasirinkite pažadinimo protokolą pagal platformą ir talpą: kuriant tarpgijinius galinius taškus, protokolas nustatomas pagal `barrier::light_barrier_free()` ir talpą. Linux sistemoje registruojamas spartinantis `membarrier`, o Windows sistemoje didelės talpos ir neribotų galinių taškų atvejais taikomas asimetrinis protokolas „karštasis kelias be aparatinės įrangos užtvaros + vienas procesų lygmens atnaujinimas sustabdytoje šoninėje srityje"; mažos talpos (kai `cap <= ASYNC_SC_MAX_BOUND`, 256) ir kitose platformose išlieka simetrinis SC. Žr. `shared::async_sc_bounded`.
- Pasirenkama runtime integracija: įjungus `rt`, to paties branduolio budinimas su 0 atominių LIFO eilute, laukimo laikas kartotinai naudoja 4KB laiko matą, o 1Hz kabliukas grąžina segmentuotos eilutės laisvus blokus.

## Savybių vartijimas

- Numatytasis kūrimas (be papildomų funkcijų): kanalai, blokuojamieji ir asinchroniniai galiniai taškai, maršrutų parinkimas, laukimo grupės, vienkartiniai kanalai ir uždarymo transliacija
- `rt` (nenumatytasis): įtraukiamas [hio_exec](https://docs.rs/hio_exec); asinchroniniams galiniams taškams pridedami `send_timeout` ir `recv_timeout`, taip pat `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ir UI pažadinimo vartai
- `spin-stats` (nenumatytasis): gijų lokalūs parinkiklių skaitikliai (`spin_stat::Stats`, `take` ir `record_*`), taip pat perduodami duomenys iš `hio_queue/spin-stats`; maršrutų parinkiklis pagal gijas registruoja lizdų aptikimų skaičių. Kai funkcija numatytuoju būdu išjungta, skaičiavimo sąnaudos yra nulinės

`rt` modulis pats yra `pub(crate)` ir neviešai eksponuojamas; įjungus, per crate šaknį eksportuojamas tik `TrimSpare`, o UI prabudimo vartai – per `ui_wake` modulį ir `ChanUiGate`.

Asinchroniniai baiginiai nepriklauso nuo `rt`: `send` ir `recv` sukuria be pakavimo būsimuosius, `send_with_timer` ir `recv_with_timer` priima bet kokį laiko matavimo būsimąjį.

## Failų išdėstymas

- `src/lib.rs`: modulių deklaracijos, baiginių ir klaidų tipų pakartotinis eksportavimas, taip pat `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` vieningas savybės.
- `src/error.rs`: kanalų veiksmų ir laukimo laiko klaidų tipai.
- `src/block_tx.rs`: blokuojantys siuntimo baiginiai `Tx`, `MTx` ir `WeakTx`.
- `src/block_rx.rs`: blokuojantys gavimo baiginiai `Rx`, `MRx`, `WeakRx` ir iteratorių vaizdas.
- `src/async_tx.rs`: asinchroniniai siuntimo baiginiai `AsyncTx`, `MAsyncTx` ir be pakavimo siuntimo būsimasis `SendFut`.
- `src/async_rx.rs`: asinchroniniai gavimo baiginiai `AsyncRx`, `MAsyncRx` ir be pakavimo gavimo būsimasis `RecvFut`.
- `src/local.rs`: to paties gijos baiginiai `LocalTx`, `LocalRx` ir `!Send` būsimieji `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: vieno gamintojo vieno vartotojo konstitucija, taip pat `Ring`, `One`, `Seg` rūšių sinonimai.
- `src/mpsc.rs`: kelių gamintojų ir vieno vartotojo konstruktoriai, taip pat `Ring`, `One`, `Seg`, `SegFifo` ir `Null` tipų sinonimai.
- `src/mpmc.rs`: kelių gamintojų ir kelių vartotojų konstruktoriai, taip pat `Ring`, `One`, `Seg`, `SegFifo` ir `Null` tipų sinonimai.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` statinių rūšių apibrėžimai.
- `src/shared.rs`: `ChanShared` branduolys, 128 baitų kešos eilute atskiriantis eilutę ir šaltą nuorodų skaitiklį.
- `src/wait/`: laukimo registras `WaitReg`, blokuojantis mazgas `BlockNode`, asinchroninis mazgas `WaitNode`, kuris gali būti pritvirtintas ateityje, ir įterptas `SingleWait`.
- `src/wait_multi.rs`: daugelio laukiklių registras `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ir `SelectRx`, su asinchroniniu įėjimu ir lizdų įgyvendinimu.
- `src/typed.rs`: `Select` to paties tipo apvalkalas `TypedSelect` ir `TypedToken`, tipų parametru kompiliavimo etape fiksuojamas gavėjas.
- `src/sel_state.rs`: `Select` ir `Multiplex` bendrinamas besavarčių atvykimo bitų žemėlapis ir laukimo būsena.
- `src/mux.rs`: svoriu apmarginta grupinė ištušinanti `Multiplex`, `Mux` ir `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: vienkartinis kanalas `OneshotTx`, `OneshotRx` ir branduolių baseinas `OneshotPool`.
- `src/null.rs`: nulinės buferio uždarymo skelbimo eilutė `NullQueue` ir `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ir `WaitGuard`.
- `src/stream.rs`: laiko matavimo lenktynių pagalba ir kartotinai naudojami `AsyncStream`, `AsyncSink` apžiūros būsenos.
- `src/rt.rs`: `rt` savybos privatus modulis, teikiantis `TrimSpare` ir laisvų blokų atstatymo hookus, eksportuojamas tik per crate šaknį kaip `TrimSpare`.
- `src/ui_wake.rs`: vienkryptis UI žadinimo vartai `ChanUiGate` `rt` funkcionalume, naudojami [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) `SleepGate`.
- `src/spin_stat.rs`: gijų lokalūs parinkiklių skaičiavimo moduliai, skirti funkcijai `spin-stats` (`Stats`, `take` ir `record_*`).
- `examples/basic.rs`: pilnas blokuojamo maršrutų parinkimo ir blokuojamo į asinchroninį pervedimo pavyzdys.
- `examples/typed_select.rs`: vienodo tipo kanalų `TypedSelect` blokuojamo maršrutų parinkimo pavyzdys.
- `examples/mem_audit.rs`: skaičiuoja neaktyvių kanalų nuolatinę atmintį, atskleidžia tris priskyrimo įvykius: konstitucija, vienkartinis siuntimas ir po ištušinimo išlaikomi rezerviniai blokas.

## Naudojimas ir sąsaja

Apatinis pilnas pavyzdys atitinka `examples/basic.rs`:

```rust
//! Demonstruoja mišrą blokuojamą ir asinchroninį hio_chan, Select maršrutų parinkimą ir rt laukimo laiką.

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
  // 1. Blokuojamas MPSC ir tarp OS gijų daugikanalio Select.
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

  // 2. Blokuojamas gamintojas -> asinchroninis hio_exec gavimo baiginys, su 4KB laiko matų rato laukimo laiku.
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

Demonstracijos išvestis du eilutes: `blocking select received: ["alpha", "beta"]` (tvarka priklauso nuo dviejų gamintojų gijų sekos) ir `hybrid async value: 42`. Antrajai daliai reikia įjungti `rt` savybę.

### Konstitucijos

`hio_chan::spsc`, `mpsc`, `mpmc` atitinkamai eksportuoja šias funkcijas:

- `bounded_block(cap)`: ribota žiedinė, blokuojantis siuntimo ir blokuojantis gavimo baiginiai.
- `bounded_async(cap)`: ribota žiedinė, asinchroninis siuntimo ir asinchroninis gavimo baiginiai.
- `bounded_block_async(cap)`: ribota žiedinė, blokuojantis siuntimo ir asinchroninis gavimo baiginiai.
- `bounded_async_block(cap)`: ribota žiedinė, asinchroninis siuntimo ir blokuojantis gavimo baiginiai.
- `one_block()`, `one_async()`: talpos 1 perdavimo eilutė.
- `unbounded_block()`, `unbounded_async()`: neribota segmentuota eilutė.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: neribotos segmentuotos eilutės globalus pirmas-įvestas-pirmas-įvykdytas variantas (`SegFifo`), pagal bilietų numerį užtikrina, kad per visus gamintojus, taip pat rankenų perkėlus tarp gijų, išlieka gavimo tvarka, kaina – daug gamintojų dalijasi viena bilietai eilute. Tiek `mpmc`, tiek `mpsc` teikia.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` ir `mpsc` to paties gijos kanalai, grąžina `LocalTx` ir `LocalRx`.
- `mpsc` ir `mpmc` taip pat turi `null_block()`, `null_async()`: uždarymo skelbimo kanalai, grąžina `CloseHandle` ir gavimo baiginius.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ir `new::<F, S, R>()`: galūnių konstravimas iš custom `Flavor`; `build_sc` privalomai abiems galams taikantis prabudimo protokolą.

Konstruktoriai grąžina galūnių porų aliasius: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ir `AsyncBlockPair<F>`; `spsc` ir `mpsc` be to turi to paties gijos `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ir `mpsc::unbounded_local_async()` `Seg` yra pagal gamintojo giją skirstoma neribota eilutė: toje pačioje gamintojo gijoje siuntimas griežtai pirmas-įvestas-pirmas-įvykdytas, tarp skirtingų gamintojų tvarka negarantuojama. Skirstymas vyksta pagal giją, o ne pagal siuntimo rankeną, todėl `MTx` ar `MAsyncTx` rankeną perkėlus į kitą giją, tos rankenos anksčiau išsiųstos žinutės gali būti priimtos vėliau nei naujoje gijoje išsiųstos. Jei po perkėlimo tarp gijų reikia išlaikyti vienos rankenos tvarką, leiskite tai rankenai siųsti vienoje gijoje arba sinchronizuokite siuntimą patys.

Kai reikia globalios tvarkos, naudokite `mpsc::unbounded_block_fifo()` arba `mpsc::unbounded_async_fifo()` (`SegFifo`): ji išlaiko vieną bilietai grandinę, gavimo baiginys mato visų gamintojų žinutes pagal siuntimo tvarką, rankenų perkėlimas tarp gijų tvarkos nesugadina; kaina – daug gamintojų siųsdami kiekvieną žinutę varžosi dėl to paties bilietai kešos eilutės, pralaidumas mažėja su gamintojų skaičiumi. Kai pralaidumas svarbesnis ir tvarka remiasi tik vienoje gijoje, naudokite numatytą `Seg`.

`mpmc::unbounded_block()` ir `mpmc::unbounded_async()` `Seg` taip pat skiriasi pagal gamintojo giją: 16 nepriklausomų `MpmcSeg` juostų kiekviena aptarnauja daugelį gamintojų ir vartotojų, vartotojai tarp juostų apskaitos skanuja. Toje pačioje gamintojo gijoje pirmas-įvestas-pirmas-įvykdytas, tarp skirtingų gamintojų be tvarkos; rankenų perkėlimo tarp gijų poveikis tas pats kaip `mpsc`. Kai reikia vienos rankenos tvarkos tarp gijų arba globalios bilietai tvarkos, naudokite `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), ji grįžta į vieną `tail`/`head` grandinę, kaina – visos gijos varžosi dėl to paties bilietai eilutės.

Dviejų numatytų `Seg` 16 juostų diegiamos pagal poreikį, kiekviena kešo tik 1/2 rezervinius blokus, tuščio kanalo nuolatinis atmintis apie 1,2 KB (MPSC) ir 0,9 KB (MPMC), vienos juostos `SegFifo` apie 2,0 KB ir 1,4 KB (`u64` krūvis). Nenaudojamos juostos žinučių blokų nepriskiria, kiekviena gamintojo juosta pirmo siuntimo metu diegia apvalkalą ir priskiria pirmąjį bloką (`u64` apvalkalas 512 baitų, blokas 2072/1024 baitų); vartotojas skenuoja pagal `used` bitų žemėlapį, vienas gamintojas aukštesnėje juostoje tik viena apžiūra. Kai kanalų daug, o siuntimo gijų mažai, pirmenybė `Ring` arba `SegFifo`.

### Blokuojantys baiginiai

`Tx`, `MTx` teikia `try_send`, `send`, `send_timeout`, `send_batch` ir `send_batch_vec`; `Rx`, `MRx` teikia `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` ir `iter`.

Abi pusės turi `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` būsenos užklausas, `into_async` paverčia asinchroniniu baiginiu. `MTx` ir `MRx` `downgrade` gauna `WeakTx`, `WeakRx`, silpnos rankenos neištęsia kanalo gyvavimo.

### Asinchroniniai baiginiai

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` teikia `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, taip pat `send_with_timer`, `recv_with_timer`. Įjungus `rt`, be to `send_timeout`, `recv_timeout`, `bind_ui_wake` ir `register_reclaim`. `MAsyncTx`, `MAsyncRx` `downgrade` duoda `WeakAsyncTx`, `WeakAsyncRx`; silpni kableliai nepratęsia kanalo gyvavimo.

`AsyncTx` ir `AsyncRx` naudoja vieno laukiančiojo registrą; `send`, `recv` ir jų laiko variantai išskirtinai perima `&mut self`, todėl tame pačiame taške gali būti tik vienas sustabdytas `future`; `MAsyncTx` ir `MAsyncRx` naudoja kelių laukiančiųjų registrą, tačiau vis tiek `&self`, todėl laukti galima vienu metu.

`AsyncStream` ir `AsyncSink` konstravimo metu atitinkamai išskirtinai perima `AsyncRx` ir `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), išsaugo būseną tarp apklausų, kad `select` ciklas galėtų pakartotinai apklausti siuntimą ir priėmimą.

### To paties gijos kanalai

Kai abi pusės naudojamos toje pačioje gijoje, budinimo protokolo tvarslai tik kaštai. `spsc::bounded_local_async`, `mpsc::bounded_local_async` ir pan. konstitucijos grąžina `LocalTx`, `LocalRx`, kurių `PhantomData<Rc<()>>` daro baiginius ir `send`, `recv` sukuriamuosius būsimuosius `!Send`, kompiliatorius atmeta perkėlimą tarp gijų, branduolis tuo pagrindu praleidžia `sc_fence`, `light_barrier` ir stabymo krašto tvarslius.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Toje pačioje gijoje galima tiesiogiai neblokuojamai siųsti ir gauti, keitinas veikimas niekada nesusistabdo.
tx.try_send(1).expect("yra laisva vieta");
assert_eq!(rx.try_recv().expect("išsiųsta eilutėje"), 1);

// Žiedui prisipylus, send būsimasis registruoja budinimą, laukia toje pačioje gijoje kito galo išsiurbimo.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` teikia `try_send`, `send`, `try_send_batch` ir būsenos užklausas, `LocalRx` teikia `try_recv`, `recv`, `try_recv_batch` ir būsenos užklausas. `mpsc` `LocalTx` galima `clone` toje pačioje gijoje, `spsc` negalima.

To paties gijos baiginiai neteikia blokuojamo siuntimo/gavimo, `into_blocking`, silpnų rankenų, `Select` registracijos ir `register_reclaim`: šios sąsajos perduotų branduolį kitai gijai arba sukeltų tarpžingsnį, prieštarautų be tvarslių prielaidai.

### Budinimo protokolas

Tarp gijų esančių taškų uždaryto Dekkerio krašto kryptys yra dvi; konstravimo metu pagal platformą ir talpą pasirenkama viena (`shared::async_sc` / `shared::async_sc_bounded`); blokuojamieji ir asinchroniniai taškai vadovaujasi ta pačia taisykle, o tik mišrus konstravimas blokuojamąjį tašką nustato kaip asimetrinį:

- Asimetriškas: karštame kelyje gamintojas atlieka tik `light_barrier`, Linuxe registruotam `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (arba Windows) tai `compiler_fence`, t. y. nulis aparatinių tvarslių kiekvienai žinutei; stabymo pusėje vienkartinis procesų lygio `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetriškas SC: abi pusės tarp skelbimo ir aptikimo atlieka po vieną `fence(SeqCst)`, apie 7,5 ns kiekvienai žinutei, bet stabymui nereikia procesų lygio atnaujinimo.

Asimetrinis sprendimas kiekvienu pranešimu sutaupo du barjerus; kaina atsireiškia tik realiai sustabdyta. Kai sustabdymo dažnis žemas, jis greitesnis (pralaidumo scenarijuose −25 % −44 %), bet kai sustabdymai tankūs – tampa 1,5–1,6 karto lėtesnis (ping-pongo forma su talpa 1). Todėl riboto galūnės numatytoji reikšmė: `cap <= ASYNC_SC_MAX_BOUND` (256) – naudoja SC, `cap > 256` ir neribota galūnė – platformos numatytasis asimetriškas protokolas; `Multiplex` kiekviena srauna pagal savo talpą pasirenka pusę. `chan/rt_*_park` scenarijui pridedama `_asym` palyginimo eilutė, `chan/rt_*_b100` scenarijui pridedama `_sc` palyginimo eilutė, `./tool/benchGuard.js` pagal jų medianinį santykį saugo šios taisyklės abu galus.

### Maršrutų parinkimas

`Select::new(mode)` sukuria selektorių; `add` grąžina `Result<usize, SelectError>`, sėkmės atveju pateikdamas lizdo numerį; `remove` atregistruoja, o `active_cnt` skaičiuoja užregistruotus kanalus. Tas pats priėmimo taškas selektoriuje užima ne daugiau kaip vieną lizdą; vieno laukiančiojo (SPSC/MPSC) priėmimo taškas vienu metu gali būti susietas tik su vienu selektoriumi; pažeidus bet kurią sąlygą grąžinamas `SelectError::AlreadySelected`, o ankstesnis susiejimas išlieka nepakitęs. Kelių laukiančiųjų (MPMC) priėmimo tašką gali bendrinti keli selektoriai. Selektorius registruoja ne daugiau kaip `sel_state::SLOT_CAP` lizdų; viršijus ribą `add` grąžina `SelectError::Full`; atmestas `add` nekeičia paruoštumo bitų rinkinio, o registravimo kaina nepriklauso nuo jau užregistruotų kanalų skaičiaus.

Blokuojamas laukimas naudoja `try_select`, `select`, `select_timeout`; asinchroninis laukimas naudoja `select_async`, `select_with_timer`, `select_timeout_async` `rt` režimu kartotinai naudoja laiko matą. `SelectMode` `Rr`, `Rand`, `Bias` nustato skenavimo tvarką, kai keli kanalai vienu metu paruošti.

`SelectToken::slot_idx` perskaityto lizdo numerį, `recv` atima žinutę iš atitinkamo gavimo baiginio; jei tokenas nebuvo suvartotas ir buvo sunaikintas, yra atleistas rezervuotas lizdas.

`state` grąžina selektoriaus ir kiekvieno kanalo bendrinamą `sel_state::SelState`; kitos gijos gali ja stebėti laukimo būseną (`is_waiting_sc`), nes pats selektorius nebūna bendrinamas tarp gijų.

Kai keli priėmėjai yra to paties tipo, galima naudoti `TypedSelect`: jo paraše priėmėjo tipas yra fiksuotas, o vykdymo metu naudojamas `Select` su `SelectMode::Rr`; lizdai, bitų vektoriai, to paties tipo elementų skenavimas ir pažadinimo protokolas visiškai sutampa. Tipų parametras tik kompiliacijos metu neleidžia naudoti skirtingų tipų priėmėjų. Sąsaja tokia pati kaip `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, o naudojant `rt` taip pat `select_timeout_async`. `TypedToken::slot_idx` nurodo lizdą, o `recv(&R)` išima pranešimą.

Apatinis pavyzdys atitinka `examples/typed_select.rs`:

```rust
//! Pavyzdys, kaip tame pačiame tipo kanale panaudoti tipo fiksuotą `TypedSelect`.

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

`Multiplex::new()` sukuria izomorfinių daugelio srautų daugikliauklį, `bounded_tx` ir `bounded_tx_with_weight` prijungia siuntimo baiginius ir grąžina `MTx`. Blokuojamas ištušinimas naudoja `try_recv`, `recv`, `recv_timeout`, asinchroninis ištušinimas naudoja `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` režimu kartotinai naudoja laiko matą. Kiekvienas kanalas per ratą ištuština ne daugiau nei sverto žinučių, `DEFAULT_WEIGHT` yra 128.

### Vienkartiniai kanalai

`oneshot::channel()` grąžina `(OneshotTx, OneshotRx)`. Siuntėjas `send(self, val)` gali būti iškviečiamas tik vieną kartą; priėmėjas gali blokuoti ir skaityti naudodamas `try_recv`, `recv` arba `recv_timeout`, taip pat gali būti naudojamas kaip `Future` arba asinchroniškai laukiamas iškviečiant `recv_with_timer`. Įjungus `rt`, prieinami `recv_timeout_async` ir `bind_ui_wake`.

`OneshotPool::new(cap)` kešo iki `cap` branduolių, `channel()` ima ir po baigimo grąžina, vėlesni prašymai pirmenybė teikiama kešuotam branduoliui.

### Uždarymo skelbimas

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` grąžina `CloseHandle` ir gavimo baiginius.

`CloseHandle` galima klonuoti; `tx_cnt` grąžina likusių rankenų skaičių, o `close` aiškiai sunaudoja dabartinę rankeną; siuntimo rankenos `is_closed` praneša, ar visi priėmimo taškai jau baigė veikti. Atlaisvinus paskutinę rankeną, priėmimo taško `recv` grąžina uždarymo klaidą.

### Laukimo grupės

`WaitGroup::new`, `with_data` ir `with_threshold` kuria laukimo grupes; `guard` sukuria `WaitGuard`, kurio destruktorius sumažina skaitiklį vienu; `set_threshold` dinamiškai keičia pažadinimo slenkstinę vertę; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` ir `wait_async` naudojami duomenims tikrinti ir laukti. Įjungus `rt`, taip pat prieinamas `bind_ui_wake`.

`InlineWaitGroup` konstantos bendrinimu nurodo slenkstį, teikia `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, pats gali būti įterptas struktūroje.

### Atminties matavimas

`examples/mem_audit.rs` įdiegia skaitantį priskyrėją, kiekvienam kanalo tipui atspausdina tris tikslaus krūtinės priskyrimo įvykius: po konstitucijos, po vienos žinutės siuntimo ir po ištušinimo išlaikyti rezerviniai blokas.

```sh
cargo run -p hio_chan --example mem_audit
```

Įterpta dalis atskirai spausdinama su `size_of`. Riboti žiedai ir žinučių blokuose dominuoja krūtinės dalis, rankenos ir skirstomų juostų masyvai dominuoja įterpta dalis.

### Vienodas veiksmas ir klaidos

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` leidžia bendriniam kodui vienodai tvarkytis su to paties tipo baiginiais.

Klaidos skirstomos pagal veiksmą: `TrySendErr` turi `Full`, `Closed`, `SendErr` reiškia, kad visi gavimo baiginiai uždaryti, `SendTimeoutErr` turi `Timeout`, `Closed`, `TryRecvErr` turi `Empty`, `Closed`, `RecvErr` reiškia, kad visi siuntimo baiginiai uždaryti, `RecvTimeoutErr` turi `Timeout`, `Closed`. Nesekmingo siuntimo klaidos visos gali per `into_inner` atgauti žinutę.

## Našumo vertinimo detalizacija

${ ./bench/detail.md }
