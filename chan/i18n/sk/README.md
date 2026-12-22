# hio_chan

Knižnica kanálov hio: to isté jadro fronty bez zámkov poskytuje súčasne blokujúce aj asynchrónne koncové body.

Statický variant kanála sa určuje pri jeho vytvorení a koncové body možno prepínať medzi režimami bez kopírovania. Čakacie uzly pre pozastavenie a prebudenie sú upevnené v objekte future alebo v zásobníkovom rámci volajúceho, takže bežné odosielanie a prijímanie nealokuje pamäť na halde.

## Vyhodnotenie výkonu

${ ./bench.md }

## Hlavné vlastnosti

- Čakacie uzly fixované v zásobníku: `SingleWait` je vložený priamo do jadra kanála, `WaitNode` je priamo poľom štruktúr `RecvFut` a `SendFut`; asynchrónne a blokujúce pozastavenie zdieľajú ten istý stavový automat a cesta čakania nevyžaduje boxovanie.
- Statické varianty: `spsc`, `mpsc` a `mpmc` vyberajú implementáciu fronty, kardinalitu producentov a konzumentov aj register čakania už počas kompilácie; `Single` a `Multi` určujú, či možno rukoväte klonovať a zdieľať medzi vláknami.
- Vzájomná prevoditeľnosť blokujúcich a asynchrónnych koncových bodov: štyri kombinácie konštruktorov pokrývajú blokujúce, asynchrónne a zmiešané odosielanie a prijímanie; `into_async` a `into_blocking` priamo prenášajú vlastníctvo jadra bez kopírovania údajov.
- Jednorazový kanál s jedinou atomickou operáciou read-modify-write: `oneshot` určuje vlastníctvo jadra pomocou samostatných príznakov ukončenia odosielateľa a prijímateľa; v dokončenom cykle prijímateľ nevykoná žiadnu atomickú operáciu. `OneshotPool` znovu používa jadrá, aby sa predišlo opakovaným alokáciám.
- Signalizácia zatvorenia: `NullQueue` neprenáša správy, iba oznámi, že všetci odosielatelia sú zatvorení; `CloseHandle` možno klonovať a pri uvoľnení poslednej rukoväte alebo explicitnom volaní `close` prebudí prijímateľa.
- Kompaktná čakacia skupina: `WaitGroup` balí bity čakania, počet stráží a počet vlastníkov do jedného 64-bitového atomického slova; `guard` a deštruktor stráže vykonajú po jednej atomickej aktualizácii. `InlineWaitGroup` možno vložiť priamo do štruktúry.
- Prvky smerovania: `Select` pomocou bitmapy registruje udalosti doručenia pre max. 64 kanálov, po presahu sa na požiadanie pripojia presahujúce slová, podporuje blokovanie aj asynchrónne čakanie; ak sú aktívne sloty rovnakého typu, celé kolo skenovania sa dokončí v monomorfizovanej funkcii. `TypedSelect` v signatúre fixuje typ prijímateľa, v čase výkonnosti prechádza rovnakým kolovým smerovaním ako `Select` a typové parametre slúžia len na odmietnutie heterogénnych prijímateľov v čase kompilácie; `Multiplex` podľa váh každého kanála vyprázdňuje izomorfné kanály.
- Kanály v jednom vlákne: `*_local_async` vracia koncové body `!Send`; kompilátor zaručuje, že oba konce zostanú v tom istom vlákne, a jadro preto vypína všetky bariéry prebudenia medzi jadrami.
- Podľa platformy a kapacity vyberte protokol pre prebudenie: pri vytváraní medzivláknových koncových bodov sa protokol určuje podľa `barrier::light_barrier_free()` a kapacity. Linux používa akcelerovaný `membarrier`, zatiaľ čo na Windows pri veľkých kapacitách a neobmedzených koncových bodoch sa využíva asymetrický protokol „hot path s nulovým hardvérovým bariérom a jedným procesovým obnovením na pozastavenej strane". Pri malých kapacitách (`cap <= ASYNC_SC_MAX_BOUND`, 256) a na ostatných platformách sa zachováva symetrický SC; pozri `shared::async_sc_bounded`.
- Voliteľná integrácia s runtime: po povolení `rt` sa prebudenia v rámci jedného jadra zaradia do fronty LIFO s 0 atomickými operáciami, časové limity znovu používajú 4KB časové koleso a háčik s frekvenciou 1 Hz recykluje voľné bloky segmentovaných front.

## Riadenie funkcií pomocou feature

- Predvolaná zostava (žiadne funkcie): kanály, blokovacie a asynchrónne koncové body, smerovače, čakacie skupiny, jednorazové kanály a vypínacie vysielanie
- `rt` (nie predvolané): zavádza [hio_exec](https://docs.rs/hio_exec); pridáva `send_timeout` a `recv_timeout` pre asynchrónne koncové body, ako aj `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` a bránu prebudenia UI
- `spin-stats` (nie predvolané): lokálne počítadlá výberu vo vlákne (`spin_stat::Stats`, `take` a `record_*`) a prevod do `hio_queue/spin-stats`; smerovač zaznamenáva počet skúšok slotov pre každé vlákno. Keď je funkcia predvolene vypnutá, náklady na počítanie sú nulové

`rt` modul je sám o sebe `pub(crate)` a nie je externálne vystavený; po povolení sa cez koreň crate vyvádza iba `TrimSpare`, brána UI prebúdzania sa vyvádza cez modul `ui_wake` a `ChanUiGate`.

Asynchrónne koncové body nezávisia od `rt`: `send` a `recv` vytvárajú objekty future bez boxovania, zatiaľ čo `send_with_timer` a `recv_with_timer` akceptujú ľubovoľný časovací objekt future.

## Usporiadanie súborov

- `src/lib.rs`: deklarácie modulov, opätovný export koncových bodov a chybových typov a zjednotené traity `BlockTx`, `BlockRx`, `AsyncTxOp` a `AsyncRxOp`.
- `src/error.rs`: typy chýb operácií kanálov a časových limitov.
- `src/block_tx.rs`: blokujúce odosielacie konce `Tx`, `MTx` a `WeakTx`.
- `src/block_rx.rs`: blokujúce prijímacie konce `Rx`, `MRx`, `WeakRx` a iterátorové pohľady.
- `src/async_tx.rs`: asynchrónne odosielacie konce `AsyncTx`, `MAsyncTx` a future odosielania bez boxovania `SendFut`.
- `src/async_rx.rs`: asynchrónne prijímacie konce `AsyncRx`, `MAsyncRx` a future prijímania bez boxovania `RecvFut`.
- `src/local.rs`: koncové body pre jedno vlákno `LocalTx`, `LocalRx` a objekty future `!Send` `LocalSendFut` a `LocalRecvFut`.
- `src/spsc.rs`: konštruktory pre jedného producenta a jedného konzumenta a aliasy variantov `Ring`, `One` a `Seg`.
- `src/mpsc.rs`: konštruktory pre viac výrobcov a jedného spotrebiteľa a aliasy pre typy `Ring`, `One`, `Seg`, `SegFifo` a `Null`.
- `src/mpmc.rs`: konštruktory pre viac výrobcov a viac spotrebiteľov a aliasy pre typy `Ring`, `One`, `Seg`, `SegFifo` a `Null`.
- `src/flavor.rs`: definície statických variantov `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single` a `Multi`.
- `src/shared.rs`: jadro `ChanShared`, ktoré oddeluje frontu a zriedkavo používané počítadlo referencií pomocou 128-bajtového riadku vyrovnávacej pamäte.
- `src/wait/`: registrácia čakania `WaitReg`, uzol blokovania `BlockNode`, asynchrónny uzol, ktorý možno ukotviť v budúcnosti `WaitNode`, a inline `SingleWait`.
- `src/wait_multi.rs`: register viacerých čakateľov `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` a `SelectRx`, vrátane asynchrónneho vchodu a implementácie slotov.
- `src/typed.rs`: rovnakotypový typový obal `TypedSelect` a `TypedToken` pre `Select`, typové parametre fixujú prijímateľa v čase kompilácie.
- `src/sel_state.rs`: bitová mapa príchodov bez zámkov a stav čakania zdieľané typmi `Select` a `Multiplex`.
- `src/mux.rs`: `Multiplex`, `Mux` a `DEFAULT_WEIGHT` pre vážené dávkové vyprázdňovanie.
- `src/oneshot.rs`: jednorazový kanál `OneshotTx`, `OneshotRx` a fond jadier `OneshotPool`.
- `src/null.rs`: fronta signalizácie zatvorenia s nulovou vyrovnávacou pamäťou `NullQueue` a `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` a `WaitGuard`.
- `src/stream.rs`: pomocník pre preteky s časovačom a znovupoužiteľné stavy vyhodnocovania `AsyncStream` a `AsyncSink`.
- `src/rt.rs`: privátne modul pod funkciou `rt`, poskytujúci `TrimSpare` a hák na zber voľných blokov; cez koreň crate sa vyvádza iba `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate`, jednosmerný okrajový spínač pre prebudenie používateľského rozhrania v rámci vlastnosti `rt`, ktorý opätovne využíva `SleepGate` z [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul lokálneho počítania výberu vo vlákne pre funkciu `spin-stats` (`Stats`, `take` a `record_*`).
- `examples/basic.rs`: úplná ukážka blokujúceho výberu a prechodu z blokujúceho na asynchrónny režim.
- `examples/typed_select.rs`: ukážka blokujúceho výberu kanálov rovnakého typu pomocou `TypedSelect`.
- `examples/mem_audit.rs`: štatistika rezidentnej pamäte nečinných kanálov, ktorá hlási udalosti alokácie v troch bodoch: po vytvorení, po jednom odoslaní a po vyprázdnení.

## Použitie a rozhrania

Nasledujúca úplná ukážka zodpovedá súboru `examples/basic.rs`:

```rust
//! Ukážka zmiešaného blokujúceho a asynchrónneho použitia hio_chan, výberu pomocou Select a časových limitov rt.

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
  // 1. Blokujúci MPSC a Select pre viacero kanálov naprieč vláknami operačného systému.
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

  // 2. Blokujúci producent -> asynchrónny prijímací koniec hio_exec s časovým limitom zo 4KB časového kolesa.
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

Ukážka vypíše dva riadky: `blokujúci výber prijal: ["alpha", "beta"]` (poradie závisí od poradia dvoch vlákien producentov) a `hybridná asynchrónna hodnota: 42`. Druhá časť vyžaduje povolenú funkciu `rt`.

### Konštruktory

`hio_chan::spsc`, `mpsc` a `mpmc` exportujú každý tieto funkcie:

- `bounded_block(cap)`: ohraničený krúžok s blokujúcim odosielacím a blokujúcim prijímacím koncom.
- `bounded_async(cap)`: ohraničený krúžok s asynchrónnym odosielacím a asynchrónnym prijímacím koncom.
- `bounded_block_async(cap)`: ohraničený krúžok s blokujúcim odosielacím a asynchrónnym prijímacím koncom.
- `bounded_async_block(cap)`: ohraničený krúžok s asynchrónnym odosielacím a blokujúcim prijímacím koncom.
- `one_block()`, `one_async()`: fronta odovzdávania s kapacitou 1.
- `unbounded_block()`, `unbounded_async()`: neohraničená segmentovaná fronta.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: varianty neohraničenej segmentovanej fronty s globálnym FIFO (`SegFifo`), ktoré podľa čísel ticketov zaručujú poradie prijímania naprieč všetkými producentmi aj po presune rukoväte medzi vláknami; cenou je zdieľanie jedného riadku ticketov viacerými producentmi. Poskytujú ich `mpmc` aj `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanály `spsc` a `mpsc` v rámci jedného vlákna, ktoré vracajú `LocalTx` a `LocalRx`.
- `mpsc` a `mpmc` navyše poskytujú `null_block()` a `null_async()`: kanály signalizácie zatvorenia, ktoré vracajú `CloseHandle` a prijímací koniec.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` a `new::<F, S, R>()`: vytvoria koncový bod z vlastného `Flavor`; `build_sc` vynucuje protokoly prebúdzania pre oboje konce.

Konštruktory vracajú aliasy dvojíc koncových bodov: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` a `AsyncBlockPair<F>`; `spsc` a `mpsc` majú navyše `LocalPair<F>` pre rovnaké vlákno.

`Seg` z `mpsc::unbounded_block()`, `mpsc::unbounded_async()` a `mpsc::unbounded_local_async()` je neohraničená fronta rozdelená do dráh podľa vlákien producentov: odosielanie v rámci toho istého vlákna producenta je striktne FIFO, medzi rôznymi producentmi nie je zaručené poradie. Rozdelenie do dráh vychádza z vlákna, nie z odosielacej rukoväte, preto po presunutí rukoväte `MTx` alebo `MAsyncTx` do iného vlákna môžu byť jej vlastné staršie správy prijaté až po správach odoslaných z nového vlákna. Ak potrebujete zachovať poradie jednej rukoväte aj po presune medzi vláknami, nechajte ju odosielať výhradne z jedného vlákna alebo odosielanie synchronizujte sami.

Ak potrebujete globálne poradie, použite `mpsc::unbounded_block_fifo()` alebo `mpsc::unbounded_async_fifo()` (`SegFifo`): zachováva jediný reťazec ticketov a prijímací koniec vidí správy všetkých producentov v poradí odoslania; ani presun rukoväte medzi vláknami nezmení poradie. Cenou je, že pri každej správe viacerí producenti súperia o ten istý riadok vyrovnávacej pamäte s číslami ticketov a priepustnosť klesá s počtom producentov. Ak je prioritou priepustnosť a spoliehate sa iba na poradie v rámci jedného vlákna, použite predvolený `Seg`.

`Seg` z `mpmc::unbounded_block()` a `mpmc::unbounded_async()` sa rovnako delí do dráh podľa vlákien producentov: 16 nezávislých dráh `MpmcSeg` obsluhuje každá viacerých producentov a konzumentov, pričom konzumenti dráhy cyklicky skenujú. V rámci toho istého vlákna producenta platí FIFO, medzi rôznymi producentmi poradie nie je zaručené; presun rukoväte medzi vláknami má rovnaké dôsledky ako pri `mpsc`. Ak potrebujete poradie jednej rukoväte naprieč vláknami alebo globálne poradie ticketov, použite `mpmc::unbounded_block_fifo()` alebo `mpmc::unbounded_async_fifo()` (`SegFifo`), ktoré sa vracajú k jedinému reťazcu `tail`/`head`; cenou je súperenie všetkých vlákien o ten istý riadok ticketov.

Obe predvolené implementácie `Seg` inštalujú 16 dráh podľa potreby a každá ukladá do vyrovnávacej pamäte iba 1 / 2 rezervné bloky; nečinný kanál zaberá približne 1,2 KB (MPSC) a 0,9 KB (MPMC), jednodráhový `SegFifo` približne 2,0 KB a 1,4 KB (užitočné zaťaženie `u64`). Nepoužité dráhy nealokujú bloky správ; obal dráhy producenta sa vytvorí a prvý blok sa alokuje až pri jej prvom odoslaní (pri `u64` má obal 512 bajtov a blok 2072 / 1024 bajtov). Konzumenti skenujú podľa bitovej mapy `used`, takže aj jediný producent na dráhe s vysokým číslom spôsobí sondu iba jednej dráhy. Ak je kanálov veľa a odosielacích vlákien málo, uprednostnite `Ring` alebo `SegFifo`.

### Blokujúce koncové body

`Tx`, `MTx` poskytujú `try_send`, `send`, `send_timeout`, `send_batch` a `send_batch_vec`; `Rx`, `MRx` poskytujú `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Oba konce poskytujú `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt` a `rx_cnt` na zisťovanie stavu; `into_async` ich konvertuje na asynchrónne koncové body. `downgrade` typov `MTx` a `MRx` vytvorí `WeakTx` a `WeakRx`; slabé rukoväte nepredlžujú životnosť kanála.

### Asynchrónne koncové body

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` poskytujú `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` ako aj `send_with_timer`, `recv_with_timer`. Po povolení `rt` sú k dispozícii navyše `send_timeout`, `recv_timeout`, `bind_ui_wake` a `register_reclaim`. `downgrade` na `MAsyncTx` a `MAsyncRx` vráti `WeakAsyncTx` resp. `WeakAsyncRx`; slabé úchyty nepredlžujú životnosť kanála.

`AsyncTx` a `AsyncRx` používajú registrátor s jedným čakacím slotom; `send`, `recv` a ich časované varianty exkluzívne požičiavajú `&mut self`, takže na rovnakom koncovom bode môže byť súčasne iba jeden pozastavený future; `MAsyncTx` a `MAsyncRx` používajú registrátor s viacerými čakajúcimi a naďalej pracujú s `&self`, takže môžu čakať súbežne.

`AsyncStream` a `AsyncSink` si pri vytváraní exkluzívne požičiavajú `AsyncRx` resp. `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), pričom si uchovávajú stav future naprieč jednotlivými prebiehaniami, aby ho výberový cyklus mohol opakovane využívať pri odosielaní a prijímaní.

### Kanály v jednom vlákne

Ak sa oba konce používajú v tom istom vlákne, bariéry protokolu prebudenia predstavujú iba náklady. Konštruktory ako `spsc::bounded_local_async` a `mpsc::bounded_local_async` vracajú `LocalTx` a `LocalRx`; ich `PhantomData<Rc<()>>` spôsobuje, že koncové body aj objekty future vytvorené pomocou `send` a `recv` sú `!Send`. Kompilátor odmietne ich presun medzi vláknami a jadro preto preskočí `sc_fence`, `light_barrier` aj bariéru na parkovacej strane.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// V rámci toho istého vlákna možno priamo neblokujúco odosielať a prijímať; pri striedavom vykonávaní sa operácie nikdy nepozastavia.
tx.try_send(1).expect("je voľné miesto");
assert_eq!(rx.try_recv().expect("zaradené do fronty"), 1);

// Keď je krúžok plný, send future zaregistruje prebudenie a počká, kým druhý koniec v tom istom vlákne neodoberie položku z fronty.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` poskytuje `try_send`, `send`, `try_send_batch` a zisťovanie stavu, `LocalRx` poskytuje `try_recv`, `recv`, `try_recv_batch` a zisťovanie stavu. `LocalTx` typu `mpsc` možno v rámci toho istého vlákna klonovať pomocou `clone`, variant `spsc` klonovať nemožno.

Koncové body pre jedno vlákno neposkytujú blokujúce odosielanie a prijímanie, `into_blocking`, slabé rukoväte, registráciu do `Select` ani `register_reclaim`: tieto rozhrania by odovzdali jadro inému vláknu alebo zaviedli hranicu medzi vláknami, čo je v rozpore s predpokladom prevádzky bez bariér.

### Protokol prebudenia

Medzivláknové koncové body majú dva spôsoby uzavretia Dekkerovej hrany; pri vytváraní sa podľa platformy a kapacity vyberie jeden z nich (`shared::async_sc` / `shared::async_sc_bounded`); blokovacie a asynchrónne koncové body dodržiavajú rovnaké pravidlo a iba zmiešané vytvorenie pevne nastaví blokovú stranu na asymetrickú:

- Asymetrický protokol: na frekventovanej ceste producent vykoná iba `light_barrier`; ak je v Linuxe zaregistrovaný `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (alebo ide o Windows), predstavuje `compiler_fence`, teda nulové hardvérové bariéry na správu. Parkujúca strana vykoná jeden `heavy_barrier` na úrovni procesu (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symetrický SC: oba konce medzi publikovaním a sondovaním vykonajú po jednom `fence(SeqCst)`, približne 7,5 ns na správu, ale parkovanie nevyžaduje vyprázdnenie na úrovni procesu.

Asymetrické riešenie ušetrí dve bariéry na správu; cena je len pri skutočnom parkovaní. Pri nízkej miere parkovania je rýchlejšie (scénar priepustnosti −25 % až −44 %), no pri hustom parkovaní naopak stratí 1,5–1,6-násobok (ping-pong tvar s kapacitou 1). Výchozí výber pre ohraničené konce je preto: `cap <= ASYNC_SC_MAX_BOUND` (256) používa SC, `cap > 256` aj neohraničené konce používajú platformovo výchozí asymetrický protokol; `Multiplex` vyberá stranu podľa kapacity každého prúdu. Scenár `chan/rt_*_park` má porovnávací riadok `_asym`, scenár `chan/rt_*_b100` má porovnávací riadok `_sc`; `./tool/benchGuard.js` ich mediánovým pomerom stráži obe krajnosti tohto pravidla.

### Výber

`Select::new(mode)` vytvorí výberový mechanizmus; `add` vráti `Result<usize, SelectError>`, pričom v prípade úspechu obsahuje číslo slotu; `remove` zruší registráciu a `active_cnt` sčíta registrované kanály. Rovnaký prijímací koncový bod môže vo výberovom mechanizme zobrať najviac jeden slot a prijímací koncový bod s jedným čakajúcim (SPSC/MPSC) môže byť v rovnakom čase priradený iba k jednému výberovému mechanizmu; porušenie ktorejkoľvek z týchto podmienok spôsobí vrátenie `SelectError::AlreadySelected` a pôvodné priradenie zostane nezmenené. Prijímací koncový bod s viacerými čakajúcimi (MPMC) môžu zdieľať viaceré výberové mechanizmy. Výberový mechanizmus môže registrovať najviac `sel_state::SLOT_CAP` slotov; pri prekročení tohto limitu `add` vráti `SelectError::Full`. Odmietnuté `add` nezmení bitmapu pripravenosti a náklady na registráciu nezávisia od počtu už registrovaných kanálov.

Blokujúce čakanie používa `try_select`, `select` a `select_timeout`; asynchrónne čakanie používa `select_async` a `select_with_timer`, pričom `select_timeout_async` pri `rt` znovu používa časové koleso. `Rr`, `Rand` a `Bias` typu `SelectMode` určujú poradie skenovania, keď je súčasne pripravených viac kanálov.

`SelectToken::slot_idx` prečíta číslo slotu a `recv` vyberie správu zo zodpovedajúceho prijímacieho konca; ak sa token znehodnotí bez spotrebovania, uvoľní vopred rezervovaný slot.

`state` vráti `sel_state::SelState`, ktorý výberový mechanizmus zdieľa s jednotlivými kanálmi; iné vlákna ho môžu použiť na sledovanie stavu čakania (`is_waiting_sc`), pretože samotný výberový mechanizmus nie je určený na používanie naprieč vláknami.

Ak je viac prijímačov rovnakého typu, možno použiť `TypedSelect`: v signatúre pevne určuje typ prijímača a počas prevádzky používa `Select` s `SelectMode::Rr`. Sloty, bitové pole, skenovanie rovnakých typov aj protokol prebudenia zostávajú úplne rovnaké; typový parameter iba v čase kompilácie odmieta prijímače iného typu. Rozhranie je rovnaké ako pri `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; pri zapnutom `rt` je k dispozícii aj `select_timeout_async`. `TypedToken::slot_idx` poskytuje slot a `recv(&R)` preberá správu.

Nasledujúca ukážka zodpovedá súboru `examples/typed_select.rs`:

```rust
//! Ukážka použitia `TypedSelect` s pevne určeným typom na kanáloch rovnakého druhu.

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

`Multiplex::new()` vytvorí multiplexor homogénnych tokov a `bounded_tx` či `bounded_tx_with_weight` pripoja odosielacie konce a vrátia `MTx`. Blokujúce vyprázdňovanie používa `try_recv`, `recv` a `recv_timeout`, asynchrónne vyprázdňovanie `recv_async` a `recv_with_timer`, pričom `recv_timeout_async` pri `rt` znovu používa časové koleso. Každý kanál môže v jednom kole vyprázdniť najviac toľko správ, aká je jeho váha; `DEFAULT_WEIGHT` je 128.

### Jednorazové kanály

`oneshot::channel()` vracia `(OneshotTx, OneshotRx)`. Odosielateľ `send(self, val)` môže byť volaný iba raz; prijímač používa `try_recv`, `recv` a `recv_timeout` na blokovanie pri čítaní, prípadne ho možno použiť priamo ako `Future` alebo zavolať `recv_with_timer` na asynchrónne čakanie. Po zapnutí `rt` sú k dispozícii `recv_timeout_async` a `bind_ui_wake`.

`OneshotPool::new(cap)` ukladá do vyrovnávacej pamäte najviac `cap` jadier, `channel()` si jedno vezme a po dokončení ho vráti; ďalšie požiadavky prednostne znovu použijú jadrá z vyrovnávacej pamäte.

### Signalizácia zatvorenia

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()` a `mpmc::null_async()` vracajú `CloseHandle` a prijímací koniec.

`CloseHandle` možno klonovať; `tx_cnt` vráti počet zostávajúcich rukovätí a `close` explicitne spotrebuje aktuálnu rukoveť; `is_closed` u rukoväte odosielateľa informuje, či všetky prijímacie koncové body ukončili činnosť. Keď sa uvoľní posledná rukoveť, `recv` na prijímacej strane vráti chybu uzavretia.

### Čakacie skupiny

`WaitGroup::new`, `with_data` a `with_threshold` vytvárajú čakacie skupiny; `guard` odvodzuje `WaitGuard`, ktorého deštrukcia znižuje počítadlo o jeden; `set_threshold` dynamicky upravuje prahovú hodnotu prebudenia; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` a `wait_async` slúžia na overovanie stavu a čakanie. Po zapnutí `rt` je k dispozícii aj `bind_ui_wake`.

`InlineWaitGroup` určuje prah konštantným generickým parametrom, poskytuje `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait` a `wait_timeout` a samotnú skupinu možno vložiť do štruktúry.

### Meranie pamäte

`examples/mem_audit.rs` inštaluje alokátor počítajúci alokácie a pre každý typ kanála vypíše tri presné položky udalostí alokácie na halde: po vytvorení, po odoslaní jednej správy a rezervné bloky, ktoré zostanú držané aj po vyprázdnení.

```sh
cargo run -p hio_chan --example mem_audit
```

Vložená časť sa navyše samostatne vypisuje pomocou `size_of`. Pri ohraničených krúžkoch a blokoch správ dominuje časť na halde, pri rukovätiach a poliach dráh dominuje vložená časť.

### Zjednotené operácie a chyby

`BlockTx`, `BlockRx`, `AsyncTxOp` a `AsyncRxOp` umožňujú generickému kódu jednotne spracovávať koncové body rovnakého druhu.

Chyby sa rozlišujú podľa operácie: `TrySendErr` má `Full` a `Closed`, `SendErr` znamená, že všetky prijímacie konce sú zatvorené, `SendTimeoutErr` má `Timeout` a `Closed`, `TryRecvErr` má `Empty` a `Closed`, `RecvErr` znamená, že všetky odosielacie konce sú zatvorené, a `RecvTimeoutErr` má `Timeout` a `Closed`. Všetky chyby neúspešného odoslania umožňujú získať správu späť pomocou `into_inner`.

## Podrobné výsledky hodnotenia výkonu

${ ./bench/detail.md }
