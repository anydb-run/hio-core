# hio_chan

Kanalska knjižnica hio: ista jezgra bez-zaključavanja reda istovremeno nudi blokirajuće i asinkrone krajeve.

Vrsta se statički određuje pri stvaranju kanala, a krajevi se mogu preusmjeriti bez kopiranja. Čvorovi čekanja za obustavu i buđenje fiksirani su u futureu ili okviru pozivnika, a uobičajena slanje i primanje ne alociraju ništa na heapu.

## Procjena performansi

${ ./bench.md }

## Ključne značajke

- Čvorovi čekanja fiksirani na stacku: `SingleWait` inliniran je u jezgru kanala, `WaitNode` izravno je polje `RecvFut`a i `SendFut`a, asinkrona i blokirajuća obustava dijele isti automata stanja, a putanja čekanja ne koristi boxing.
- Statičke vrste: `spsc`, `mpsc`, `mpmc` na razini kompajlera odabiru implementaciju reda, kardinalnost proizvođača i konzumera te registar čekanja; `Single` i `Multi` označavaju može li se ručka klonirati i dijeliti između niti.
- Međusobna povezanost blokirajućih i asinkronih krajeva: četiri kombinacije konstrukcija pokrivaju blokirajuće, asinkrono i miješano slanje/primanje; `into_async` i `into_blocking` izravno prebacuju vlasništvo jezgre, bez kopiranja podataka.
- Jednokrati kanal s jednim atomskim očitavanjem-pismom: `oneshot` koristi izlazne zastavice pošiljatelja i primatelja za određivanje vlasništva jezgre, završena runda na strani primatelja nema atomske operacije; `OneshotPool` ponovno koristi jezgre kako bi izbjegao ponovna alociranja.
- Prijenos zatvaranja: `NullQueue` ne prenosi poruke, već samo javlja da su svi pošiljatelji zatvoreni; `CloseHandle` se može klonirati, a oslobađanje zadnje ručke ili eksplicitni `close` budi primatelja.
- Kompaktna skupina čekanja: `WaitGroup` pakira bitove čekanja, broj stražara i broj vlasnika u jedan 64-bitni atomski znak; `guard` i destrukcija stražara svaki izvršavaju jednu atomsku ažuriranje; `InlineWaitGroup` se može izravno ugraditi.
- Primitivi za usmjeravanje: `Select` pomoću bitmape bilježi događaje dolaska za do 64 kanala; nakon prekoračenja, riječi prelijeva dodjeljuju se prema potrebi; podržani su blokirajuće i asinkrono čekanje; kada su aktivni slotovi istog tipa, skeniranje punog kruga izvršava se unutar jedne monomorfne funkcije. `TypedSelect` u potpisu fiksira tip primaoca, u vrijeme izvođenja slijedi isti rotacijski put `Select`-a, a parametar tipa u vrijeme kompilacije služi isključivo za odbijanje primaoca drugog tipa; `Multiplex` prazni homogene kanale prema težini po kanalu.
- Kanal u istoj niti: `*_local_async` vraća `!Send` krajeve, kompajler osigurava da obje strane ostaju u istoj niti, jezgra stoga isključi sve međujedrične ograde buđenja.
- Odaberite protokol buđenja prema platformi i kapacitetu: pri izgradnji međuvretenskih krajnjih točaka protokol se određuje na temelju `barrier::light_barrier_free()` i kapaciteta. Linux registrira ubrzani `membarrier`, dok na Windowsu veliki kapaciteti i neograničeni krajnji točkovi koriste asimetrični protokol „vruće staze bez hardverskih ograda uz jedno ažuriranje na razini procesa u mirovanju“. Mali kapaciteti (`cap <= ASYNC_SC_MAX_BOUND`, 256) i ostale platforme zadržavaju simetrični SC; vidjeti `shared::async_sc_bounded`.
- Opcionalna integracija s runtimeom: nakon uključivanja `rt`, buđenje u istoj jezgri ulazi u LIFO red s 0 atomskih operacija, istek vremena reiskorišća 4 KB vremenski kotač, a 1 Hz hook oslobađa slobodne blokove segmentiranih redova.

## Kontrola značajki

- Zadana izgradnja (bez značajki): kanali, blokirajući i asinkroni krajnji točkovi, odabir staze, skupine čekanja, jednokratni kanali i emitiranje zatvaranja
- `rt` (nije zadano): uvodi [hio_exec](https://docs.rs/hio_exec); dodaje `send_timeout` i `recv_timeout` za asinkrone krajnje točkove, kao i `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` i vrata za buđenje UI-ja
- `spin-stats` (nije zadano): lokalni brojači odabirača po vretenu (`spin_stat::Stats`, `take` i `record_*`), uz prosljeđivanje `hio_queue/spin-stats`; odabirač bilježi broj detekcija utora po vretenu; kada je značajka isključena, trošak brojanja iznosi nula

Modul `rt` sam po sebi je `pub(crate)` i nije izložen prema van; nakon uključivanja izvozi se isključivo preko korijena cratea `TrimSpare`, a vrata buđenja UI-ja izvoze se putem modula `ui_wake` i `ChanUiGate`.

Asinkroni krajevi ne ovise o `rt`: `send` i `recv` stvaraju zero-boxing futureove, `send_with_timer` i `recv_with_timer` prihvaćaju bilo kakve vremenske futureove.

## Raspored datoteka

- `src/lib.rs`: deklaracije modula, preusmjeravanje vrsta krajeva i grešaka, te jedinstveni traitovi `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: vrste grešaka kanalskih operacija i isteka vremena.
- `src/block_tx.rs`: blokirajući krajevi za slanje `Tx`, `MTx` i `WeakTx`.
- `src/block_rx.rs`: blokirajući krajevi za primanje `Rx`, `MRx`, `WeakRx` i iteratorijski pregledi.
- `src/async_tx.rs`: asinkroni krajevi za slanje `AsyncTx`, `MAsyncTx` i zero-boxing future za slanje `SendFut`.
- `src/async_rx.rs`: asinkroni krajevi za primanje `AsyncRx`, `MAsyncRx` i zero-boxing future za primanje `RecvFut`.
- `src/local.rs`: krajevi u istoj niti `LocalTx`, `LocalRx` i `!Send` futureovi `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstrukt za jednog proizvođača i jednog konzumenta, te vrstni aliasi `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktor za više proizvođača i jednog potrošača te sinonimi za vrste `Ring`, `One`, `Seg`, `SegFifo` i `Null`.
- `src/mpmc.rs`: konstruktor za više proizvođača i više potrošača te sinonimi za vrste `Ring`, `One`, `Seg`, `SegFifo` i `Null`.
- `src/flavor.rs`: statičke vrstne definicije `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: `ChanShared` jezgra, red i hladni referentni brojač odvojeni 128-bajtnim redakom ukeša.
- `src/wait/`: registar čekanja `WaitReg`, čvor blokiranja `BlockNode`, asinkroni čvor `WaitNode` koji se može fiksirati u budućem te ugradni `SingleWait`.
- `src/wait_multi.rs`: registar više čekatelja `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` i `SelectRx`, uključujući asinkroni ulaz i implementaciju slotova.
- `src/typed.rs`: tipovne omotnice istog tipa `TypedSelect` i `TypedToken` za `Select`; parametar tipa fiksira primaoca u vrijeme kompilacije.
- `src/sel_state.rs`: bezednačka bitmapa dolazka i stanje čekanja koje dijele `Select` i `Multiplex`.
- `src/mux.rs`: `Multiplex` i `Mux` za težinski serijski praznjenje te `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: jednokanal `OneshotTx`, `OneshotRx` i pool jezgri `OneshotPool`.
- `src/null.rs`: red za prijenos zatvaranja bez bufera `NullQueue` i `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` i `WaitGuard`.
- `src/stream.rs`: pomoćni elementi za utrku s mjerenjem vremena te ponovno koristljiva stanja opitivanja `AsyncStream` i `AsyncSink`.
- `src/rt.rs`: privatni modul pod značajkom `rt`, pruža `TrimSpare` i hook za oporavak slobodnih blokova; izvozi se isključivo preko korijena cratea `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate`, jednosmjerna UI vrata za buđenje pod značajkom `rt`, ponovno koristi `SleepGate` iz [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul za lokalno brojanje odabirača po vretenu u okviru značajke `spin-stats` (`Stats`, `take` i `record_*`).
- `examples/basic.rs`: potpuni primjer blokirajućeg usmjeravanja i prijelaza s blokirajućeg na asinkroni.
- `examples/typed_select.rs`: primjer blokirajućeg usmjeravanja `TypedSelect`om za kanale istog tipa.
- `examples/mem_audit.rs`: praćenje stalne memorije praznog kanala, izvješće alociranih događaja po tri kategorije: nakon konstrukcije, nakon jednog slanja i nakon pražnjenja.

## Upotreba i sučelja

Sljedeći potpuni primjer odgovara `examples/basic.rs`:

```rust
//! Demonstracija miješanog blokirajućeg i asinkronog hio_chan, Select usmjeravanja i rt isteka vremena.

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
  // 1. Blokirajući MPSC i višekanalni Select preko operativnih niti.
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

  // 2. Blokirajući proizvođač -> asinkroni hio_exec primaćki kraj, s 4 KB vremenskim kotačem za istek.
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

Demonstracija ispisuje dva retka: `blocking select received: ["alpha", "beta"]` (red ovisi o sljedećnosti dvaju proizvođačkih niti) i `hybrid async value: 42`. Drugi dio zahtijeva uključenu značajku `rt`.

### Konstruktori

`hio_chan::spsc`, `mpsc`, `mpmc` svaki izvozi sljedeće funkcije:

- `bounded_block(cap)`: ograničeni prsten, blokirajući kraj za slanje i blokirajući kraj za primanje.
- `bounded_async(cap)`: ograničeni prsten, asinkroni kraj za slanje i asinkroni kraj za primanje.
- `bounded_block_async(cap)`: ograničeni prsten, blokirajući kraj za slanje i asinkroni kraj za primanje.
- `bounded_async_block(cap)`: ograničeni prsten, asinkroni kraj za slanje i blokirajući kraj za primanje.
- `one_block()`, `one_async()`: red za prijenos s kapacitetom 1.
- `unbounded_block()`, `unbounded_async()`: bezgranični segmentirani red.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globalna FIFO varijanta bezgraničnog segmentiranog reda (`SegFifo`), red primanja zagarantiran po rednom broju za sve proizvođače te nakon premještanja ručke između niti; cijena je da više proizvođača dijeli istu redak rednog broja. `mpmc` i `mpsc` oba nude.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanali u istoj niti za `spsc` i `mpsc`, vraćaju `LocalTx` i `LocalRx`.
- `mpsc` i `mpmc` imaju i `null_block()`, `null_async()`: kanal za prijenos zatvaranja, vraća `CloseHandle` i primaćki kraj.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` i `new::<F, S, R>()`: konstruira krajnje točke iz prilagođenog `Flavora`; `build_sc` nametne protok buđenja za obje krajnje točke.

Konstruktore vraćaju aliase parova krajnjih točaka: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` i `AsyncBlockPair<F>`; `spsc` i `mpsc` dodatno nude `LocalPair<F>` u istoj niti.

`Seg` u `mpsc::unbounded_block()`, `mpsc::unbounded_async()` i `mpsc::unbounded_local_async()` je bezgranični red podijeljen po proizvođačkim nitima: slanje unutar iste proizvođačke niti strogo je FIFO, a između različitih proizvođača nema garancije reda. Dijeljenje je po niti, a ne po ručki za slanje, stoga nakon premještanja ručke `MTx` ili `MAsyncTx` u drugu nit, ranije poslane poruke te ručke mogu biti primljene nakon poruka koje je poslala nova nit. Ako nakon međunitskog premještanja treba zadržati red jedne ručke, ručka treba slati iz fiksne niti ili slanje sinkronizirati ručno.

Za globalni red prebacite se na `mpsc::unbounded_block_fifo()` ili `mpsc::unbounded_async_fifo()` (`SegFifo`): zadržava pojedini lanac ulaznica, primaćki kraj vidi poruke svih proizvođača u redosljednosti slanja, a premještanje ručke između niti ne narušava red; cijena je da više proizvođača za svaku poruku natječe za istu redak ukeša rednog broja, a propusnost opada s brojem proizvođača. Ako je prioritet propusnost i oslanjanje samo na red unutar jedne niti, koristite zadani `Seg`.

`Seg` u `mpmc::unbounded_block()` i `mpmc::unbounded_async()` također je podijeljen po proizvođačkim nitima: 16 neovisnih `MpmcSeg` pruga svaka obrađuje više proizvođača i više konzumenata, konzumenti rotacijski skeniraju pruge. FIFO unutar iste proizvođačke niti, bez reda između različitih proizvođača; utjecaj međunitskog premještanja ručke isti je kao kod `mpsc`. Ako treba red jedne ručke između niti ili globalni red po rednom broju, prebacite se na `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), vraća se na pojedini `tail`/`head` lanac, cijena je da sve niti natječu za istu redak rednog broja.

16 pruga zadanih `Seg`ova instaliraju se po potrebi, svaka kešira 1/2 rezervna bloka; prazan kanal zauzima oko 1,2 KB (MPSC) i 0,9 KB (MPMC), jednopriga `SegFifo` oko 2,0 KB i 1,4 KB (u64 teret). Nekorištene pruge ne alociraju poručne blokove; svaka proizvođačka pruga instalira omotač i alocira prvi blok tek pri prvom slanju (za u64 omotač 512 bajta, blok 2072/1024 bajta); konzumenti skeniraju `used` bitmapu, pojedini proizvođač na visoko brojanu prugu traži samo jednu. Pri velikom broju kanala i malom broju sljedivih niti prioritet `Ring` ili `SegFifo`.

### Blokirajući krajevi

`Tx` i `MTx` nude `try_send`, `send`, `send_timeout`, `send_batch` i `send_batch_vec`; `Rx` i `MRx` nude `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` i `iter`.

Oba kraja nude upite za stanje: `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` pretvara u asinkroni kraj. `downgrade` na `MTx` i `MRx` daje `WeakTx` i `WeakRx`; slabe ručke ne produžavaju život kanala.

### Asinkroni krajevi

`AsyncTx`, `MAsyncTx`, `AsyncRx` i `MAsyncRx` nude `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` te `send_with_timer` i `recv_with_timer`. Nakon uključivanja `rt` dostupni su dodatno `send_timeout`, `recv_timeout`, `bind_ui_wake` i `register_reclaim`. Metoda `downgrade` na `MAsyncTx` i `MAsyncRx` vraća `WeakAsyncTx` odnosno `WeakAsyncRx`; slabi ručici ne produljavaju životni vijek kanala.

`AsyncTx` i `AsyncRx` koriste registar s jednim utorom za čekanje; `send`, `recv` i njihove vremenski ograničene varijante isključivo posuđuju `&mut self`, pa na istom kraju može postojati samo jedan suspendirani future; `MAsyncTx` i `MAsyncRx` koriste registar s više čekaoca, ali i dalje koriste `&self` te mogu čekati istodobno.

`AsyncStream` i `AsyncSink` pri izradi isključivo posuđuju `AsyncRx` odnosno `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), čuvajući stanje futurea između poziva ispitivanja, kako bi petlja `select` mogla ponovljivo ispitivati slanje i primanje.

### Kanali u istoj niti

Kada se oba kraja koriste u istoj niti, ograde buđnoga protokola su samo trošak. Konstruktori poput `spsc::bounded_local_async`, `mpsc::bounded_local_async` vraćaju `LocalTx` i `LocalRx`, čiji `PhantomData<Rc<()>>` čini krajeve i futureove nastale `send`om i `recv`om `!Send`; kompajler odbacuje međunitsko premještanje, jezgra prema tome preskače `sc_fence`, `light_barrier` i ograde na ivici zaustavljanja.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// U istoj niti slanje i primanje mogu se izvoditi izravno bez blokiranja; kod izmjeničnog rada nikad se ne obustavi.
tx.try_send(1).expect("slobodno mjesto");
assert_eq!(rx.try_recv().expect("u redu"), 1);

// Kad je prsten pun, send future registrira buđenje i čeka da proturečni kraj u istoj niti izvuče.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` nudi `try_send`, `send`, `try_send_batch` i upite za stanje; `LocalRx` nudi `try_recv`, `recv`, `try_recv_batch` i upite za stanje. `LocalTx` kod `mpsc` može se klonirati u istoj niti, kod `spsc` nije klonabilan.

Krajevi u istoj niti ne nude blokirajuće slanje/primanje, `into_blocking`, slabe ručke, registraciju `Select` ni `register_reclaim`: ta sučelja predala bi jezgru drugoj niti ili uvela međunitsku granicu, što je u sukobu s pretpostavkom bez ograde.

### Protokol buđenja

Za krajeve između niti postoje dva načina zatvaranja Dekkerovih rubova; pri izradi se prema platformi i kapacitetu bira jedan od njih (`shared::async_sc` / `shared::async_sc_bounded`; blokirani i asinkroni krajevi slijede isto pravilo, a samo miješana izrada fiksira blokirani kraj na asimetričnu stranu):

- Asimetrično: na toplom putu proizvođač izvodi samo `light_barrier`; kada je na Linuxu registriran `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ili na Windowsu), to je `compiler_fence`, tj. bez hardverskih ogradama po poruci; strana zaustavljanja plaća jedno osvježenje procesne razine `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetrično SC: oba kraja između objavljivanja i otkrivanja izvode po jednu `fence(SeqCst)`, oko 7,5 ns po poruci, ali zaustavljanje ne zahtijeva osvježenje procesne razine.

Asimetrijska shema štedi dvije barijere po poruci, a trošk nastupa tek kod stvarnog zadržavanja. Kod niskog udjela zadržavanja brža je (scenariji propusnosti: −25 % do −44 %), no kod gustog zadržavanja zaostaje 1,5–1,6× (ping-pong oblik s kapacitetom 1). Stoga je zadana vrijednost za ograničene krajeve: `cap <= ASYNC_SC_MAX_BOUND` (256) → SC; `cap > 256` i neograničeni krajevi → zadani asimetrijski protokol platforme; `Multiplex` za svaki tok bira stranu prema vlastitom kapacitetu. Scenariji `chan/rt_*_park` sadrže redove za usporedbu s `_asym`, scenariji `chan/rt_*_b100` sadrže redove za usporedbu s `_sc`, a `./tool/benchGuard.js` putem njihovih medijanskih omjera čuva obje granice ovog pravila.

### Usmjeravanje

`Select::new(mode)` stvara selektor; `add` vraća `Result<usize, SelectError>`, pri čemu u slučaju uspjeha nosi broj utora; `remove` poništava registraciju, a `active_cnt` broji registrirane kanale. Isti kraj za primanje može zauzimati najviše jedan utor u selektoru, a kraj za primanje s jednim čekaocem (SPSC/MPSC) u istom trenutku može biti povezan s jednim selektorom; kršenje bilo kojeg od tih ograničenja vraća `SelectError::AlreadySelected`, pri čemu se postojeća veza ne mijenja. Krajevi za primanje s više čekaoca (MPMC) mogu dijeliti više selektora. Selektor može registrirati najviše `sel_state::SLOT_CAP` utora; kada se taj broj prekorači, `add` vraća `SelectError::Full`; odbijeni poziv `add` ne mijenja bitmapu spremnih utora, a trošak registracije ne ovisi o broju već registriranih kanala.

Blokirajuće čekanje koristi `try_select`, `select`, `select_timeout`; asinkrono čekanje koristi `select_async`, `select_with_timer`; `select_timeout_async` pod `rt` reiskorišća vremenski kotač. `Rr`, `Rand`, `Bias` u `SelectMode` određuju red skeniranja kad je više kanala istovremeno spremno.

`SelectToken::slot_idx` očitava broj utora, `recv` izvlači poruku s odgovarajućeg primaćkog kraja; ako se token ne potroši već destruiruje, oslobađa se preduzeto mjesto.

`state` vraća `sel_state::SelState` koji selektor dijeli s pojedinim kanalima; druge niti mogu pomoću njega promatrati stanje čekanja (`is_waiting_sc`), jer sam selektor nije dostupan između niti.

Kada je više primatelja istog tipa, može se upotrijebiti `TypedSelect`: on u potpisu fiksira tip primatelja, a tijekom izvršavanja zapravo je `Select` s `SelectMode::Rr`; utori, bitovna slika, skeniranje istih tipova i protokol buđenja potpuno su isti. Parametar tipa samo tijekom kompajliranja odbija primatelje različitih tipova. Sučelje je isto kao kod `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, a uz `rt` dodatno i `select_timeout_async`. `TypedToken::slot_idx` daje utor, a `recv(&R)` izvlači poruku.

Sljedeći primjer odgovara `examples/typed_select.rs`:

```rust
//! Demonstracija uporabe `TypedSelect` s fiksnim tipom na kanalima iste vrste.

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

`Multiplex::new()` stvara izomorfni višestruki multiplexer; `bounded_tx` i `bounded_tx_with_weight` spajaju pošiljateljske krajeve i vraćaju `MTx`. Blokirajuće praznjenje koristi `try_recv`, `recv`, `recv_timeout`; asinkrono praznjenje koristi `recv_async`, `recv_with_timer`; `recv_timeout_async` pod `rt` reiskorišća vremenski kotač. Svaki kanal u svakom krugu prazni najviše težinu poruka, `DEFAULT_WEIGHT` je 128.

### Jedinokanal

`oneshot::channel()` vraća `(OneshotTx, OneshotRx)`. Metodu `send(self, val)` na šaljućem kraju moguće je pozvati samo jednom; primajući krajnji točak blokira čitanje putem `try_recv`, `recv` ili `recv_timeout`, a može se izravno upotrebljavati i kao `Future` ili putem `recv_with_timer` asinkrono čekati. Nakon uključivanja `rt` dostupni su `recv_timeout_async` i `bind_ui_wake`.

`OneshotPool::new(cap)` kešira najviše `cap` jezgri; `channel()` uzima i vraća nakon završetka, kasniji zahtjevi prioritetno reiskorištavaju keširane jezgre.

### Prijenos zatvaranja

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` vraćaju `CloseHandle` i primaćki kraj.

`CloseHandle` može se klonirati; `tx_cnt` vraća preostali broj ručki, a `close` izričito troši trenutačnu ručku; `is_closed` na ručki za slanje javlja jesu li svi krajevi za primanje već izašli. Kada se posljednja ručka oslobodi, `recv` na kraju za primanje vraća pogrešku zatvaranja.

### Skupine čekanja

`WaitGroup::new`, `with_data` i `with_threshold` stvaraju skupinu čekanja; `guard` izrađuje `WaitGuard`, čiji destruktor smanjuje brojač za jedan; `set_threshold` dinamički mijenja prag buđenja; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` i `wait_async` služe za upit i čekanje, a nakon uključivanja `rt` dodatno je dostupan i `bind_ui_wake`.

`InlineWaitGroup` konstantnim genericom određuje prag; nudi `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; sam se može ugraditi u strukturu.

### Mjerenje memorije

`examples/mem_audit.rs` instalira brojački alokator i za svaki kanal ispisuje tri precizna heap događaja alociranja: nakon konstrukcije, nakon slanja jedne poruke i nakon pražnjenja još zadržani rezervni blokovi.

```sh
cargo run -p hio_chan --example mem_audit
```

Inline dijelovi dodatno se ispisuju preko `size_of`. Ograničeni prstenovi i poručni blokovi prvenstveno su heap; ručke i polja pruga prvenstveno su inline.

### Jedinstvene operacije i greške

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` omogućavaju generičkom kodu ujedno postupanje s istovrsnim krajevima.

Greške se razlikuju po operaciji: `TrySendErr` ima `Full` i `Closed`; `SendErr` označava da su svi primaćki krajevi zatvoreni; `SendTimeoutErr` ima `Timeout` i `Closed`; `TryRecvErr` ima `Empty` i `Closed`; `RecvErr` označava da su svi pošiljateljski krajevi zatvoreni; `RecvTimeoutErr` ima `Timeout` i `Closed`. Greške neuspjeha slanja sve omogućavaju oporavak poruke preko `into_inner`.

## Detalji procjene performansi

${ ./bench/detail.md }
