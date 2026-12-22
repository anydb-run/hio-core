# hio_chan

Knjižnica kanalov hio: en sam jedro vrste brez zaklepanja hkrati ponuja blokirajoče in asinkrone konice.

Vrsta kanala se določi ob nastajanju, konice pa lahko brez kopiranja zamenjajo smer. Vozli čakanja za zadržanje in zbuditev so pripeti na bodočnost ali okvir klicateljskega sklada; navadno pošiljanje in prejemanje ne dodeljuje spomnilnika na kopici.

## Vrednotenje zmogljivosti

${ ./bench.md }

## Glavne lastnosti

- Vozli čakanja na skladi: `SingleWait` je vgrajen v jedro kanala, `WaitNode` pa neposredno kot polje `RecvFut` in `SendFut`; asinkrono in blokirajoče čakanje si delita isti samodejni stroj za stanja, pot čakanja pa ne uporablja škatle.
- Statistične vrste: `spsc`, `mpsc`, `mpmc` se na stopnji prevajanja izbere vrsta vrste, multipliciteta proizvajalcev in potrošnikov ter registracija čakanja; `Single` in `Multi` označujeta, ali so ročišča klonirka in deljena med niti.
- Blokirajoče in asinkrone konice so med seboj združljive: štiri kombinacije gradnje pokrijejo blokirajoče, asinkrono in mešano pošiljanje in prejemanje; `into_async` in `into_blocking` neposredno preneseta lastništvo jedra brez kopiranja podatkov.
- Enkratni kanal s samodejnim atomarnim branjem in pisanjem: `oneshot` z izstopnimi zastavami pošiljatelja in prejemnika določi lastništvo jedra; zaključena serija na strani prejemnika ne vsebuje atomarnih operacij; `OneshotPool` ponovno uporabi jedro, da izogiba ponovni dodelitvi.
- Širjenje zapiranja: `NullQueue` ne prenosi sporočil, ampak samo obvesti, da so vsi pošiljatelji zaprli; `CloseHandle` je klonirka, s sprostitvijo zadnjega ročišča ali izrecnim `close` se prejemnik zbudi.
- Kompaktna skupina čakanja: `WaitGroup` zbere čakalne bite, število straž in število lastnikov v en sam 64-bitni atomarni znak; `guard` in razgradnja straža vsak izvedeta eno atomarno posodobitev; `InlineWaitGroup` se lahko neposredno vgradi.
- Primitivi za usmerjanje: `Select` s bitovo masko registrira dogodke prihoda za največ 64 kanalov, po prekoračitvi te omejitve pa po potrebi pripne prelitne besede; podpira blokirajoče in asinhrono čakanje; kadar so aktivni sloti enakega tipa, celotni krog skeniranja se izvede znotraj monomorfne funkcije. `TypedSelect` v podpisu fiksira tip prejemnika, med izvajanjem pa sledi enotnemu rotacijskemu usmerjanju kot `Select`; tipni parametri le zavrnejo prejemnike različnega tipa v času kompilacije; `Multiplex` prazni izomorfne kanale po uteži vsakega kanala.
- Kanali iste niti: `*_local_async` vrne konici z `!Send`, prevajalnik zagotovi, da oboje ostane v isti niti; jedro zato izklopi vse medjedrske ograje za zbuditev.
- Protokol za prebujanje se izbere glede na platformo in kapaciteto: pri konstrukciji medvlakenčnih končnih točk se protokol določi po `barrier::light_barrier_free()` in kapaciteti; Linux ima registriran pospešen `membarrier`, na Windowsu pa velike kapacitete in neomejene končne točke uporabljajo asimetrični protokol »vroča pot brez strojne pregrade + en sam procesni prenos na mirovanem boku«, majhne kapacitete (`cap <= ASYNC_SC_MAX_BOUND`, 256) in ostale platforme pa ohranijo simetrični SC; glejte `shared::async_sc_bounded`.
- Izbiralna integracija z izvajalnim okoljem: ob omogočitvi `rt` se zbuditev v isti jedri vvrsti z LIFO s 0 atomarnimi operacijami, započasitve ponovno uporabijo 4 KB časovni krog, s 1 Hz kljukico pa se reciklirajo proste bloke razdeljenih vrst.

## Krmiljenje s lastnostmi

- Privzeta gradnja (prazne lastnosti): kanali, blokirajoče in asinhrono končne točke, usmerjanje, skupine čakanja, enkratni kanali in širjenje ob zaprtju
- `rt` (neprivzeto): uvedba [hio_exec](https://docs.rs/hio_exec); dodani `send_timeout` in `recv_timeout` za asinhrono končno točko ter `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` in vrata za prebujanje v UI
- `spin-stats` (neprivzeto): lokalni števec izbiralnika za vsako vlakno (`spin_stat::Stats`, `take` in `record_*`), posreduje `hio_queue/spin-stats`; usmerjevalnik po vlakah beleži število preizkusov režic; ko je privzeto izklopljeno, je strošek štetja enak nič

`rt` modul je sam `pub(crate)` in ni javno dostopen; po vkloplju se izvozi samo `TrimSpare` s korena cratea, UI vrat za prebujanje pa sta dostopna prek modula `ui_wake` in `ChanUiGate`.

Asinkrone konice ne odvisujejo od `rt`: `send` in `recv` ustvarita bodočnosti brez škatle, `send_with_timer` in `recv_with_timer` pa sprejmeta poljubno časovno bodočnost.

## Razvrstitev datotek

- `src/lib.rs`: izjava modula, ponovni izvoz konic in vrst napak ter enotni lastnosti `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: vrste napak kanalnih operacij in započasitev.
- `src/block_tx.rs`: blokirajoči pošiljni konici `Tx`, `MTx` in `WeakTx`.
- `src/block_rx.rs`: blokirajoči prejemni konici `Rx`, `MRx`, `WeakRx` in pogled na iterator.
- `src/async_tx.rs`: asinkroni pošiljni konici `AsyncTx`, `MAsyncTx` in bodočnost pošiljanja brez škatle `SendFut`.
- `src/async_rx.rs`: asinkroni prejemni konici `AsyncRx`, `MAsyncRx` in bodočnost prejemanja brez škatle `RecvFut`.
- `src/local.rs`: konici iste niti `LocalTx`, `LocalRx` in `!Send` bodočnosti `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: graditelj za enega proizvajalca in enega potrošnika ter vzdevki vrst `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktorji za več proizvajalcev in enega porabnika ter vrstne sopomenke `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: konstruktorji za več proizvajalcev in več porabnikov ter vrstne sopomenke `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: opredelitve statističnih vrst `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: jedro `ChanShared`, ločeno s 128-bajtno predpomnjsko vrsto med vrsto in hladnim referentnim števcem.
- `src/wait/`: čakalni register `WaitReg`, blokirni vozli `BlockNode`, asinhroni vozli `WaitNode`, ki se lahko pričnejo v prihodnosti, ter vgrajen `SingleWait`.
- `src/wait_multi.rs`: registracija za več čakalcev `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` in `SelectRx`, vključno s vstopišči in implementacijo vtičnic.
- `src/typed.rs`: enotipna ovojnica `TypedSelect` in `TypedToken` za `Select`, s tipnimi parametri v času kompilacije fiksira tip prejemnika.
- `src/sel_state.rs`: skupna bitna mapa prisotnosti brez zaklepanja in stanje čakanja za `Select` in `Multiplex`.
- `src/mux.rs`: uteženo serijsko praznjenje `Multiplex`, `Mux` in `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: enkratni kanal `OneshotTx`, `OneshotRx` in bazen jedrov `OneshotPool`.
- `src/null.rs`: vrsta za širjenje zapiranja brez ponovnega pomnilnika `NullQueue` in `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` in `WaitGuard`.
- `src/stream.rs`: pomožniki za časovno tekmo in ponovno uporabljivo stanje izpolnitve `AsyncStream` in `AsyncSink`.
- `src/rt.rs`: zasebni modul pod lastnostjo `rt`, ponuja `TrimSpare` in kljuko za prevzem praznih blokov, izvozi se samo s korena cratea kot `TrimSpare`.
- `src/ui_wake.rs`: enostranski prag za prebujanje UI pod značko `rt`, `ChanUiGate`, ki ponovno uporablja `SleepGate` iz [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul za lokalno štetje izbiralnika za vsako vlakno v okviru lastnosti `spin-stats` (`Stats`, `take` in `record_*`).
- `examples/basic.rs`: popoln prikaz blokirajočega izbiranja poti in preoblikovanja iz blokirajočega v asinkrono.
- `examples/typed_select.rs`: prikaz blokirajočega izbiranja poti z `TypedSelect` za istovrstne kanale.
- `examples/mem_audit.rs`: izračun stalno pridržanega spomnilnika prostega kanala, s poročanjem dodelitvenih dogodkov po treh postavkah: po gradnji, po enkratnem pošiljanju in po praznjenju.

## Uporaba in vmesniki

Spodnji popoln primer ustreza `examples/basic.rs`:

```rust
//! Prikaz mešanega blokirajočega in asinkronega hio_chan, izbiranja poti Select in započasitve rt.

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
  // 1. Blokirajoč MPSC in večkanalni Select prek OS niti.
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

  // 2. Blokirajoči proizvajalec -> asinkroni prejemnik hio_exec, s 4 KB časovnim krogom započasitve.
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

Prikaz izpiše dve vrstici: `blocking select received: ["alpha", "beta"]` (vrstni red je odvisen od zaporedja dveh proizvajalskih niti) in `hybrid async value: 42`. Drugi del zahteva omogočeno lastnost `rt`.

### Graditelji

Moduli `hio_chan::spsc`, `mpsc` in `mpmc` izvažajo spodnje funkcije:

- `bounded_block(cap)`: omejen krog, blokirajoča pošiljna in blokirajoča prejemna konica.
- `bounded_async(cap)`: omejen krog, asinkrona pošiljna in asinkrona prejemna konica.
- `bounded_block_async(cap)`: omejen krog, blokirajoča pošiljna konica in asinkrona prejemna konica.
- `bounded_async_block(cap)`: omejen krog, asinkrona pošiljna konica in blokirajoča prejemna konica.
- `one_block()`, `one_async()`: vrsta za prenos s kapaciteto 1.
- `unbounded_block()`, `unbounded_async()`: neomejena razdeljena vrsta.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globalna FIFO varianta neomejene razdeljene vrste (`SegFifo`), s številko predpisa zagotovi vrstni red prejemanja prek vseh proizvajalcev in tudi po preselitvi ročišča v drugo nit; cena je skupna predpisna vrsta za več proizvajalcev. Ponujata ga `mpmc` in `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanali iste niti za `spsc` in `mpsc`, vrneta `LocalTx` in `LocalRx`.
- `mpsc` in `mpmc` imata tudi `null_block()`, `null_async()`: kanal za širjenje zapiranja, vrne `CloseHandle` in prejemno konico.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` in `new::<F, S, R>()`: gradnja koncev iz lastnega `Flavor`a; `build_sc` prisili protokol prebujanja na obeh straneh.

Konstruktor vrne sinonime za parje: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` in `AsyncBlockPair<F>`; `spsc` in `mpsc` imata tudi `LocalPair<F>` v isti niti.

`Seg` v `mpsc::unbounded_block()`, `mpsc::unbounded_async()` in `mpsc::unbounded_local_async()` je neomejena vrsta, razdeljena po proizvajalskih niti: pošiljanje znotraj iste proizvajalske niti je strogo FIFO, med različnimi proizvajalci pa ni zagotovljene vrstne. Razdelitev temelji na niti, ne na pošiljnem ročišču, zato se sporočila ročišča `MTx` ali `MAsyncTx`, ki ga preselimo v drugo nit, lahko prejmejo šele po sporočilih, ki jih pošlje nova nit. Če po preselitvi prek niti želimo ohraniti vrstni red posameznega ročišča, naj ročišče pošilja iz ene same niti ali pa pošiljanje uskladimo ročno.

Če potrebujemo globalno vrstni red, uporabimo namesto tega `mpsc::unbounded_block_fifo()` ali `mpsc::unbounded_async_fifo()` (`SegFifo`): ohrani en sam predpisni veriž, prejemnik vidi sporočila vseh proizvajalcev v vrstnem redu pošiljanja, preseljenje ročišča prek niti ne zmedi vrstnega reda; cena je, da vsak proizvajalec za vsako sporočilo teče za isto predpomnjsko vrsto predpisov, kar zmanjša prehod s številom proizvajalcev. Če imamo prednost pri prehodnosti in smo odvisni le od vrstnega reda znotraj ene niti, uporabimo privzeto `Seg`.

`Seg` v `mpmc::unbounded_block()` in `mpmc::unbounded_async()` je prav tako razdeljen po proizvajalskih niti: 16 samostojnih pasov `MpmcSeg` vsak ločeno obravnava več proizvajalcev in potrošnikov, potrošniki pa med pasovi vrstno pregledujejo. Znotraj iste proizvajalske niti je vrstni red FIFO, med različnimi proizvajalci pa ni vrstnega reda; vpliv preselitve ročišča prek niti je enak kot pri `mpsc`. Če potrebujemo vrstni red posameznega ročišča prek niti ali globalni predpisni vrstni red, uporabimo `mpmc::unbounded_block_fifo()` ali `mpmc::unbounded_async_fifo()` (`SegFifo`), ki se vrne na eno samo verižo `tail`/`head`; cena je, da vse niti tekmujejo za isto predpisno vrsto.

16 pasov privzetih `Seg` se namešča po potrebi, vsak predpomni le 1 oz. 2 zalogovna bloka; prazen kanal stalno zadrži približno 1,2 KB (MPSC) oziroma 0,9 KB (MPMC), en pas `SegFifo` pa približno 2,0 KB oziroma 1,4 KB (nalog `u64`). Neuporabljeni pasovi ne dodeljujejo sporočilnih blokov; vsak proizvajalski pas priloži ovoj in dodeli prvi blok šele ob prvem pošiljanju (pri `u64`: ovoj 512 B, blok 2072 / 1024 B); potrošnik preiskuje po `used` bitni mapi, posamezen proizvajalec v visoko številčnem pasu pa preiskuje samo enega. Pri veliko kanalov in malo pošiljalskih niti je bolje izbrati `Ring` ali `SegFifo`.

### Blokirajoče konice

`Tx`, `MTx` ponujata `try_send`, `send`, `send_timeout`, `send_batch` in `send_batch_vec`; `Rx`, `MRx` ponujata `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Obe konici imata povpraševalne metode `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` preoblikuje v asinkrono konico. `downgrade` na `MTx` in `MRx` vrne `WeakTx` oziroma `WeakRx`; šibko ročišče ne podaljša življenjske dobe kanala.

### Asinkrone konice

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ponujajo `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` ter `send_with_timer`, `recv_with_timer`. Po vklopu `rt` so na voljo tudi `send_timeout`, `recv_timeout`, `bind_ui_wake` in `register_reclaim`. `downgrade` na `MAsyncTx` oziroma `MAsyncRx` da `WeakAsyncTx` oziroma `WeakAsyncRx`; šibki roki ne podaljšujeta življenjske dobe kanala.

`AsyncTx` in `AsyncRx` uporabljata registracijo z enim čakalnim režem; `send`, `recv` in njuni časovno nadzorovani različici izključno izposojata `&mut self`, zato ima končni točki hkrati lahko le eno začasno zaustavljeno funkcijo future; `MAsyncTx` in `MAsyncRx` uporabljata registracijo z več čakajočimi, vendar še vedno `&self`, kar omogoča vzporedno čakanje.

`AsyncStream` in `AsyncSink` ob konstrukciji izključno izposojata oziroma `AsyncRx` in `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), shranjujeta stanje future med posameznimi klici polenjenja in ga omogočata ponovnemu polnjenju sprejemanja ter pošiljanja v zanki select.

### Kanali iste niti

Ko sta konici v uporabi v isti niti, so ograje protokola zbuditve le odvečno strošek. Graditelji `spsc::bounded_local_async`, `mpsc::bounded_local_async` itd. vrnejo `LocalTx` in `LocalRx`; `PhantomData<Rc<()>>` naredi konici in bodočnosti, ki jih ustvarita `send` in `recv`, `!Send`, prevajalnik pa zavrne preseljenje prek niti; jedro zato preskoči `sc_fence`, `light_barrier` in ograje za zadržanje.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Znotraj iste niti lahko neposredno in neblokadej pošiljamo in prejemanjemo; v izmenju se nikoli ne zadržita.
tx.try_send(1).expect("prost prostor");
assert_eq!(rx.try_recv().expect("v vrsti"), 1);

// Ko je krog poln, bodočnost send registrira zbuditev in čaka, da se nasprotna konica v isti niti izprazni.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ponuja `try_send`, `send`, `try_send_batch` in povpraševalne metode, `LocalRx` pa `try_recv`, `recv`, `try_recv_batch` in povpraševalne metode. `LocalTx` v `mpsc` lahko kloniramo znotraj iste niti, pri `spsc` pa ni mogoče klonirati.

Konice iste niti ne ponujajo blokirajočega pošiljanja in prejemanja, `into_blocking`, šibkih ročiš, registracije `Select` in `register_reclaim`: ti vmesniki bi jedro predali drugi niti ali pa uvedli mejo med niti, kar bi bilo v nasprotju s predpostavko brez ograj.

### Protokol za zbuditev

Mednitni končni točki imata dve poti za zapiranje Dekkerjevega roba; ob konstrukciji se glede na platformo in zmogljivost izbere ena od dveh (`shared::async_sc` / `shared::async_sc_bounded`); blokirajoči in asinhroni končni točki sledita istemu pravilu, le mešana konstrukcija fiksira blokirajoči končni točki na asimetrično pot:

- Asimetrično: na vroči poti proizvajalec izvede le `light_barrier`; ko je na Linuxu registriran `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ali Windows), je to `compiler_fence`, torej nič hardverskih ograj na sporočilo; stranka zadržanja plača eno procesno `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetrično SC: obe konici med objavo in ugotovitvijo izvedeta po eno `fence(SeqCst)`, približno 7,5 ns na sporočilo, vendar zadržanje ne potrebuje procesnega ponovnega nalaganja.

Asimetrični pristop pri vsakem sporočilu prihrani dve ogradi; cena se plača le ob dejanskem zadržanju. Pri nizki stopnji zadržanja je hitrejši (scenariji prenosne kapacitete −25 % −44 %), pri gostem zadržanju pa je 1,5–1,6-krat počasnejši (ping-pong oblika s kapaciteto 1). Zato je privzeta vrednost za omejene konce: `cap <= ASYNC_SC_MAX_BOUND` (256) uporabi SC, `cap > 256` in neomejeni konci pa privzeti asimetrični protokol platforme; `Multiplex` vsak tok izbere svojo stran glede na kapaciteto. Scenariji `chan/rt_*_park` vsebujejo primerjalno vrstico `_asym`, scenariji `chan/rt_*_b100` pa primerjalno vrstico `_sc`, `./tool/benchGuard.js` pa s mediansko razmerjem med njimi varuje obe strani tega pravila.

### Izbiranje poti

`Select::new(mode)` ustvari izbirnik; `add` vrne `Result<usize, SelectError>` in ob uspehu nosi številko reža; `remove` prekliče registracijo, `active_cnt` pa šteje registrirane kanale. Sprejemni končni točki znotraj izbirnika zasede največ en rež; sprejemni končni točki z enim čakajočim (SPSC/MPSC) je lahko hkrati vezan le en izbirnik; kršitev katere koli omejitve vrne `SelectError::AlreadySelected`, obstoječa vezava pa ostane nespremenjena. Sprejemni končni točki z več čakajočimi (MPMC) lahko deli več izbirnikov. Izbirnik lahko registrira največ `sel_state::SLOT_CAP` režov; ko je meja presežena, `add` vrne `SelectError::Full`; zavrnjen `add` ne spremeni bitovske mape pripravljenosti, strošek registracije pa ni odvisen od števila že registriranih kanalov.

Blokirajoče čakanje uporablja `try_select`, `select`, `select_timeout`; asinkrono čakanje uporablja `select_async`, `select_with_timer`, `select_timeout_async` pa pod `rt` ponovno uporabi časovni krog. `Rr`, `Rand`, `Bias` v `SelectMode` določita vrstni red pregledovanja, ko je več kanalov hkrati pripravljenih.

`SelectToken::slot_idx` prebere številko mesta, `recv` pa vzame sporočilo z ustreznega prejemnega konca; če se žeton razgradi neupoštevani, sprosti predrezervirano mesto.

`state` vrne `sel_state::SelState`, ki ga izbirnik deli z vsakim kanalom; druge niti ga lahko uporabijo za opazovanje stanja čakanja (`is_waiting_sc`), saj izbirnik sam ni mednitni.

Ko so tipi več sprejemnikov enaki, je na voljo `TypedSelect`: v podpisu fiksira tip sprejemnika, med izvajanjem pa je preprosto `Select` s `SelectMode::Rr`; režice, bitna polja, iskanje enakih tipov in protokol za prebujanje ostanejo povsem enaki; tipovski parameter zgolj v času prevajanja zavrne sprejemnike drugih tipov. Vmesnik je enak kot pri `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; v `rt` je še `select_timeout_async`. `TypedToken::slot_idx` podaja režico, `recv(&R)` izvleče sporočilo.

Spodnji prikaz ustreza `examples/typed_select.rs`:

```rust
//! Prikaz uporabe tipno fiksiranega `TypedSelect` na kanalih iste vrste.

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

`Multiplex::new()` ustvari večpotni ponavljavec izomorfnih tokov; `bounded_tx` in `bounded_tx_with_weight` pripnem pošiljno konico in vrneta `MTx`. Blokirajoče praznjenje uporablja `try_recv`, `recv`, `recv_timeout`; asinkrono praznjenje uporablja `recv_async`, `recv_with_timer`, `recv_timeout_async` pa pod `rt` ponovno uporabi časovni krog. Vsak kanal v vsakem kolesu prazni največ toliko sporočil kot utež, `DEFAULT_WEIGHT` je 128.

### Enkratni kanal

`oneshot::channel()` vrne `(OneshotTx, OneshotRx)`. Pošiljatelj `send(self, val)` je mogoče poklicati le enkrat; sprejemnik blokira z `try_recv`, `recv` in `recv_timeout` ali pa se uporabi neposredno kot `Future` oziroma pokliče `recv_with_timer` za asinhrono čakanje; ob vklopljenem `rt` sta na voljo `recv_timeout_async` in `bind_ui_wake`.

`OneshotPool::new(cap)` predpomni največ `cap` jedrov; `channel()` jih odvzame in po zaključku vrne, nadaljnja povpraševanja imajo prednost pri ponovni uporabi predpomnjenih jedrov.

### Širjenje zapiranja

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` vrnejo `CloseHandle` in prejemno konico.

`CloseHandle` je kloniran; `tx_cnt` vrne preostalo število ročajev, `close` pa eksplicitno porabi trenutni ročaj; `is_closed` pri ročaju pošiljajočega končnega točka sporoča, ali so vsi sprejemni končni točki že zapustili. Ko se sprosti zadnji ročaj, `recv` na sprejemnem končnem točku vrne napako zaprtja.

### Skupina čakanja

`WaitGroup::new`, `with_data` in `with_threshold` ustvarijo skupino čakanja; `guard` izpelje `WaitGuard`, ki ob uničenju zmanjša števec za eno; `set_threshold` dinamično prilagodi prag za prebujanje; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` in `wait_async` omogočajo preverjanje stanja in čakanje; ob vklopljenem `rt` je še `bind_ui_wake`.

`InlineWaitGroup` dobi prag s konstantno spremenljivko, ponuja `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` in ga je mogoče neposredno vgraditi v strukturo.

### Merjenje spomnilnika

`examples/mem_audit.rs` namesti števec dodeljevalca in za vsak kanal izpiše tri natančne dogodke dodelitve na kopici: po gradnji, po pošiljanju enega sporočila in po praznjenju (še pridržani zalogovni bloki).

```sh
cargo run -p hio_chan --example mem_audit
```

Vgrajeni del se ločeno izpiše s `size_of`. Omejeni krogi in sporočilni bloki so predvsem del kopice, ročišča in razdeljeni pasovi pa predvsem vgrajeni del.

### Enotne operacije in napake

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` omogočajo splošni kodi enotno obravnavo konic iste vrste.

Napake so razlikovane po operaciji: `TrySendErr` ima `Full` in `Closed`, `SendErr` pomeni, da so vse prejemne konice zaprte, `SendTimeoutErr` ima `Timeout` in `Closed`, `TryRecvErr` ima `Empty` in `Closed`, `RecvErr` pomeni, da so vse pošiljne konice zaprte, `RecvTimeoutErr` ima `Timeout` in `Closed`. Napake neuspešnega pošiljanja lahko s `into_inner` povrnemo sporočilo.

## Podrobnosti vrednotenja zmogljivosti

${ ./bench/detail.md }
