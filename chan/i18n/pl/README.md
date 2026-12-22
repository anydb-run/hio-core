# hio_chan

Biblioteka kanałów hio: ten sam rdzeń bezzamkowej kolejki udostępnia jednocześnie blokowe i asynchroniczne końcówki.

Statyczny wariant jest ustalany w momencie tworzenia kanału; końcówki mogą zmieniać kierunek zero-copy. Węzły oczekujące na zawieszenie i wybudzenie są zamocowane w future lub na ramce stosu wołającego; zwykła transmisja nie alokuje pamięci dynamicznej.

## Test wydajności

${ ./bench.md }

## Kluczowe cechy

- Węzły oczekujące zamocowane na stosie: `SingleWait` jest wstrzyknięte inline w rdzeń kanału, `WaitNode` stanowi bezpośrednio pole `RecvFut` i `SendFut`; zawieszenie asynchroniczne i blokowe współdzielą tę samą maszynę stanów, ścieżka oczekiwania nie wykonuje opakowania (boxing).
- Statyczne warianty: `spsc`, `mpsc`, `mpmc` w fazie kompilacji wybierają implementację kolejki, kardynalność produkcyjną i konsumpcyjną oraz rejestr oczekujących; `Single` i `Multi` oznaczają, czy uchwyt można klonować i współdzielić między wątkami.
- Współdziałanie blokowych i asynchronicznych końcówek: cztery kombinacje konstrukcyjne pokrywają blokową, asynchroniczną i hybrydową transmisję; `into_async` i `into_blocking` bezpośrednio przenoszą własność rdzenia, nie kopiując danych.
- Kanał jednorazowy z pojedynczą atomową operacją odczytaj-modyfikuj-zapisz: `oneshot` używa osobnych flag wyjścia nadawcy i odbiorcy do określenia właściciela rdzenia; zakończona runda nie wykonuje operacji atomowej po stronie odbiorcy; `OneshotPool` ponownie wykorzystuje rdzenie, aby uniknąć powtórnych alokacji.
- Broadcast zamknięcia: `NullQueue` nie przenosi wiadomości – jedynie sygnalizuje, że wszyscy nadawcy zamknęli; `CloseHandle` jest klonowalny – zwolnienie ostatniego uchwytu lub jawne `close` wybudza odbiorcę.
- Kompaktowa grupa oczekujących: `WaitGroup` spakowuje bit oczekiwania, licznik strażników i licznik właścicieli do jednego atomowego słowa 64-bitowego; `guard` i destrukcja strażnika wykonują po jednej aktualizacji atomowej; `InlineWaitGroup` można bezpośrednio osadzić.
- Prymitywy routingu: `Select` rejestruje za pomocą bitmapy zdarzenia dotarcia do maks. 64 kanałów; po przekroczeniu limitu w razie potrzeby dołącza słowa przelewu, obsługując oczekiwanie blokujące i asynchroniczne; gdy aktywne sloty są jednorodne, pełne skanowanie rundy realizowane jest w funkcji monomorficznej. `TypedSelect` blokuje typ odbiorcy w sygnaturze; w czasie uruchamiania wykonuje ten sam obieg rundowy co `Select`, a parametry typów służą wyłącznie do odrzucenia odbiorców innego typu w fazie kompilacji; `Multiplex` opróżnia kanały izomorficzne według wag przypisanych do każdego kanału.
- Kanały wątkowe: `*_local_async` zwraca końcówki `!Send`; kompilator gwarantuje, że obie końcówki pozostają w tym samym wątku, dzięki czemu rdzeń wyłącza wszystkie międzyrdzeniowe bariery wybudzenia.
- Wybór protokołu budzenia w zależności od platformy i pojemności: podczas tworzenia punktów końcowych międzywątkowych protokół jest określany na podstawie `barrier::light_barrier_free()` oraz pojemności; w systemie Linux zarejestrowano przyspieszenie `membarrier`, a na Windowsie duże pojemności i punkty końcowe o nieograniczonej pojemności korzystają z asymetrycznego protokołu „gorąca ścieżka z zerową barierą sprzętową + jednorazowe odświeżenie na poziomie procesu w trybie spoczynku”; dla małych pojemności (`cap <= ASYNC_SC_MAX_BOUND`, 256) oraz pozostałych platform obowiązuje symetryczny SC — zobacz `shared::async_sc_bounded`.
- Opcjonalna integracja z runtime: po włączeniu `rt` wybudzenie tego samego rdzenia jest umieszczane na stosie LIFO bez operacji atomowych, timeouty ponownie używają koła czasowego 4 KB, a hak 1 Hz odzyskuje wolne bloki kolejek segmentowych.

## Sterowanie flagami

- Domyślna kompilacja (brak dodatkowych funkcji): kanały, punkty końcowe blokujące i asynchroniczne, wybieranie ścieżki, grupy oczekiwania, kanały jednorazowe oraz rozgłoszenia zamknięcia
- `rt` (niedomyślnie): wprowadzono [hio_exec](https://docs.rs/hio_exec); dodano `send_timeout` i `recv_timeout` dla punktów końcowych asynchronicznych oraz `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` i bramkę budzenia UI
- `spin-stats` (niedomyślnie): wątkowo lokalne liczniki selektorów (`spin_stat::Stats`, `take` oraz `record_*`) z przekazywaniem do `hio_queue/spin-stats`; selektor ścieżki rejestruje liczbę prób sondowania slotów per wątek; gdy funkcja jest wyłączona (domyślnie), narzut liczenia wynosi zero

Moduł `rt` jest sam w sobie `pub(crate)` i nie jest wystawiany na zewnątrz; po włączeniu eksportuje wyłącznie `TrimSpare` przez korzeń crate, a bramkę wybudzania UI eksportuje moduł `ui_wake` wraz z `ChanUiGate`.

Końcówki asynchroniczne nie zależą od `rt`: `send` i `recv` generują future bez opakowania; `send_with_timer` i `recv_with_timer` akceptują dowolny future z licznikiem czasu.

## Układ plików

- `src/lib.rs`: deklaracje modułów, reeksport typów końcówek i błędów oraz zjednoczone trait `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: typy błędów operacji kanałowych i timeoutów.
- `src/block_tx.rs`: blokowe nadajniki `Tx`, `MTx` i `WeakTx`.
- `src/block_rx.rs`: blokowe odbiorniki `Rx`, `MRx`, `WeakRx` i widoki iteratora.
- `src/async_tx.rs`: asynchroniczne nadajniki `AsyncTx`, `MAsyncTx` i future nadawania bez opakowania `SendFut`.
- `src/async_rx.rs`: asynchroniczne odbiorniki `AsyncRx`, `MAsyncRx` i future odbioru bez opakowania `RecvFut`.
- `src/local.rs`: wątkowe końcówki `LocalTx`, `LocalRx` oraz future `!Send` – `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstruktor pojedynczego nadawcy i odbiorcy oraz aliasy wariantów `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktor dla modelu wieloproducent–jednokonsument oraz aliasy typów `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: konstruktor dla modelu wieloproducent–wielokonsument oraz aliasy typów `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: definicje statycznych wariantów `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: rdzeń `ChanShared` z izolacją kolejki i zimnych liczników odwołań na wierszu cache 128 bajtów.
- `src/wait/`: rejestr oczekiwania `WaitReg`, węzeł blokady `BlockNode`, węzeł asynchroniczny `WaitNode` możliwy do przypięcia w przyszłości oraz inline `SingleWait`.
- `src/wait_multi.rs`: rejestr wielu oczekujących `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` oraz `SelectRx`, zawierające wejścia asynchroniczne i implementacje slotów.
- `src/typed.rs`: jednorodowa obudowa typu `TypedSelect` oraz `TypedToken` dla `Select`, blokująca typ odbiorcy w fazie kompilacji za pomocą parametrów typów.
- `src/sel_state.rs`: bezzamkowa bitmapa dotarć i stan oczekiwania współdzielony przez `Select` i `Multiplex`.
- `src/mux.rs`: `Multiplex` z wagowym batchowym opróżnianiem, `Mux` i `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: kanał jednorazowy `OneshotTx`, `OneshotRx` i pula rdzeni `OneshotPool`.
- `src/null.rs`: bezbuforowa kolejka broadcastu zamknięcia `NullQueue` i `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` i `WaitGuard`.
- `src/stream.rs`: pomocnicze funkcje wyścigu czasowego oraz ponownie używany stan pollingu `AsyncStream` i `AsyncSink`.
- `src/rt.rs`: prywatny moduł pod cechą `rt`, udostępniający `TrimSpare` i haczyk odzyskiwania wolnych bloków; przez korzeń crate eksportowany jest wyłącznie `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate` — jednokrawędziowa bramka przebudzenia UI w ramach cechy `rt`, wykorzystująca `SleepGate` z [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: moduł wątkowo lokalnego liczenia selektorów dla funkcji `spin-stats` (`Stats`, `take` oraz `record_*`).
- `examples/basic.rs`: kompletny przykład selekcji blokowej i konwersji blokowej do asynchronicznej.
- `examples/typed_select.rs`: przykład selekcji blokowej dla jednorodnych kanałów `TypedSelect`.
- `examples/mem_audit.rs`: pomiar stałej pamięci kanali w stanie pusty, raportujące zdarzenia alokacji w trzech kategoriach: po konstrukcji, po pojedynczej transmisji i po opróżnieniu.

## Użycie i interfejs

Poniższy kompletny przykład odpowiada `examples/basic.rs`:

```rust
//! Demonstracja mieszanej transmisji blokowej i asynchronicznej hio_chan, selekcji Select oraz timeoutów rt.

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
  // 1. Blokowy MPSC i wielokanałowy Select między wątkami OS.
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

  // 2. Blokowy nadawca -> asynchroniczny odbiornik hio_exec z timeoutem koła czasowego 4 KB.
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

Przykład wyprowadza dwa wiersze: `blocking select received: ["alpha", "beta"]` (kolejność zależy od kolejności dwóch wątków nadawców) oraz `hybrid async value: 42`. Druga część wymaga włączenia flagi `rt`.

### Konstruktorzy

`hio_chan::spsc`, `mpsc`, `mpmc` eksportują odpowiednio następujące funkcje:

- `bounded_block(cap)`: ograniczony pierścień, blokowy nadajnik i blokowy odbiornik.
- `bounded_async(cap)`: ograniczony pierścień, asynchroniczny nadajnik i asynchroniczny odbiornik.
- `bounded_block_async(cap)`: ograniczony pierścień, blokowy nadajnik i asynchroniczny odbiornik.
- `bounded_async_block(cap)`: ograniczony pierścień, asynchroniczny nadajnik i blokowy odbiornik.
- `one_block()`, `one_async()`: kolejka przejściowa o pojemności 1.
- `unbounded_block()`, `unbounded_async()`: bezgraniczna kolejka segmentowa.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: wariant globalny FIFO bezgranicznej kolejki segmentowej (`SegFifo`); numer biletu gwarantuje kolejność odbioru niezależnie od liczby nadawców oraz po przeniesieniu uchwytu między wątkami, kosztem współdzielenia jednego wiersza cache numerów biletów przez wielu nadawców. Dostępny w `mpmc` i `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: kanały wątkowe dla `spsc` i `mpsc`, zwracają `LocalTx` i `LocalRx`.
- `mpsc` i `mpmc` oferują również `null_block()`, `null_async()`: kanał broadcastu zamknięcia, zwraca `CloseHandle` i odbiornik.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` oraz `new::<F, S, R>()`: konstruują pary końcówek z niestandardowym `Flavor`; `build_sc` wymusza protokół wybudzania po obu stronach.

Konstruktory zwracają aliasy par końcówek: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` oraz `AsyncBlockPair<F>`; `spsc` i `mpsc` oferują dodatkowo jednowątkowe `LocalPair<F>`.

`Seg` w `mpsc::unbounded_block()`, `mpsc::unbounded_async()` i `mpsc::unbounded_local_async()` to bezgraniczna kolejka podzielona na pasy według wątku nadawcy: nadawanie w obrębie tego samego wątku nadawcy jest ściśle FIFO, między różnymi nadawcami brak gwarancji kolejności. Podział opiera się na wątku, nie na uchwycie nadawczym, dlatego po przeniesieniu uchwytu `MTx` lub `MAsyncTx` do innego wątku wcześniejsze wiadomości tego uchwytu mogą zostać odebrane po wiadomościach wysłanych z nowego wątku. Aby zachować kolejność pojedynczego uchwytu po przeniesieniu między wątkami, należy nadawać z jednego wątku lub zsynchronizować nadawanie samodzielnie.

Gdy potrzebna jest globalna kolejność, użyj `mpsc::unbounded_block_fifo()` lub `mpsc::unbounded_async_fifo()` (`SegFifo`): utrzymuje pojedynczy łańcuch biletów, odbiornik widzi wiadomości wszystkich nadawców w kolejności nadawania, a przeniesienie uchwytu między wątkami nie zaburza kolejności; koszt to rywalizacja o jeden wiersz cache numerów biletów przy każdej wiadomości od każdego nadawcy, a przepustowość spada wraz z liczbą nadawców. Gdy priorytetem jest przepustowość i wystarcza kolejność w obrębie jednego wątku, użyj domyślnego `Seg`.

`Seg` w `mpmc::unbounded_block()` i `mpmc::unbounded_async()` również dzieli się na pasy według wątku nadawcy: 16 niezależnych pasów `MpmcSeg` obsługuje każdy wielu nadawców i wielu odbiorców, odbiorcy rotacyjnie skanują między pasami. W obrębie jednego wątku nadawcy obowiązuje FIFO, między różnymi nadawcami brak kolejności; wpływ przeniesienia uchwytu między wątkami jest identyczny jak w `mpsc`. Gdy wymagana jest kolejność pojedynczego uchwytu między wątkami lub globalna kolejność biletów, użyj `mpmc::unbounded_block_fifo()` lub `mpmc::unbounded_async_fifo()` (`SegFifo`), które wracają do pojedynczego łańcucha `tail`/`head`; koszt to rywalizacja wszystkich wątków o jeden wiersz cache numerów biletów.

Domyślne `Seg` z 16 pasami instaluje je na żądanie; każdy pas buforuje jedynie 1/2 bloki zapasowe. Stały rozmiar pustego kanału wynosi ok. 1,2 KB (MPSC) i 0,9 KB (MPMC), pojedynczy pas `SegFifo` ok. 2,0 KB i 1,4 KB (dla ładu `u64`). Nieużywane pasy nie alokują bloków wiadomości – powłoka i pierwszy blok są alokowane dopiero przy pierwszym nadawaniu w danym pasie (dla `u64`: powłoka 512 B, blok 2072/1024 B). Odbiorcy skanują bitmapę `used`; pojedynczy nadawca w wysokim pasie wymaga tylko jednej detekcji. Gdy jest wiele kanałów, ale mało wątków nadawczych, preferuj `Ring` lub `SegFifo`.

### Blokowe końcówki

`Tx` i `MTx` udostępniają `try_send`, `send`, `send_timeout`, `send_batch` oraz `send_batch_vec`; `Rx` i `MRx` udostępniają `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` i `iter`.

Obie strony mają zapytania `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` konwertuje do końcówki asynchronicznej. `downgrade` na `MTx` i `MRx` zwraca `WeakTx` / `WeakRx` – uchwyt słaby nie wydłuża życia kanału.

### Asynchroniczne końcówki

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` udostępniają `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` oraz `send_with_timer`, `recv_with_timer`. Po włączeniu `rt` dostępne są dodatkowo `send_timeout`, `recv_timeout`, `bind_ui_wake` i `register_reclaim`. Metoda `downgrade` na `MAsyncTx` i `MAsyncRx` zwraca `WeakAsyncTx` i `WeakAsyncRx`; słabe uchwyty nie przedłużają czasu życia kanału.

`AsyncTx` i `AsyncRx` używają rejestru z pojedynczym gniazdem oczekiwania; `send`, `recv` oraz ich warianty czasowe wyłączają `&mut self`, przez co dla tego samego punktu końcowego może istnieć tylko jeden zawieszony future; `MAsyncTx` i `MAsyncRx` używają rejestru z wieloma oczekującymi, nadal przyjmując `&self`, co pozwala na współbieżne oczekiwanie.

`AsyncStream` i `AsyncSink` podczas konstruowania wyłączo pożyczają odpowiednio `AsyncRx` i `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), zapisując stan future między iteracjami, aby pętla select mogła wielokrotnie odpytywać o odbiór i wysyłanie.

### Kanały wątkowe

Gdy obie końcówki są używane w tym samym wątku, bariery protokołu wybudzenia są jedynie kosztem. Konstruktorzy takie jak `spsc::bounded_local_async`, `mpsc::bounded_local_async` zwracają `LocalTx` i `LocalRx`, których `PhantomData<Rc<()>>` sprawia, że końcówki oraz future z `send` i `recv` są `!Send`; kompilator odrzuca przenoszenie między wątkami, a rdzeń w związku z tym pomija `sc_fence`, `light_barrier` i bariery krawędzi parkowania.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// W tym samym wątku można bezpośrednio nadawać i odbierać bez blokady; w trybie naprzemiennym nigdy nie ulega zawieszeniu.
tx.try_send(1).expect("dostępne miejsce");
assert_eq!(rx.try_recv().expect("wpisane do kolejki"), 1);

// Gdy pierścień jest pełny, future nadawania rejestruje wybudzenie i czeka na wyjęcie przez parę w tym samym wątku.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` oferuje `try_send`, `send`, `try_send_batch` i zapytania o stan; `LocalRx` oferuje `try_recv`, `recv`, `try_recv_batch` i zapytania o stan. `LocalTx` w `mpsc` można klonować w tym samym wątku; w `spsc` nie jest klonowalny.

Wątkowe końcówki nie oferują blokowego nadawania/odbioru, `into_blocking`, uchwytów słabych, rejestracji w `Select` ani `register_reclaim`: te interfejsy przekazują rdzeń innemu wątkowi lub wprowadzają granicę międzywątkową, co jest sprzeczne z założeniem braku barier.

### Protokół wybudzenia

Międzywątkowe punkty końcowe mają dwie ścieżki domykania krawędzi Dekkera; podczas konstruowania wybiera się jedną z dwóch opcji w zależności od platformy i pojemności (`shared::async_sc` / `shared::async_sc_bounded`); punkty końcowe blokujące i asynchroniczne podlegają tej samej zasadzie, a jedynie konstrukcja mieszana przypisuje punktowi blokującemu wariant asymetryczny:

- Asymetryczny: na ścieżce gorącej nadawca wykonuje jedynie `light_barrier`; gdy Linux zarejestrował `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (lub na Windowsie), jest to `compiler_fence`, czyli zero sprzętowych barier na wiadomość; strona parkowania płaci jedno procesowe `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symetryczny SC: obie strony wykonują po jednym `fence(SeqCst)` między publikacją a detekcją; ok. 7,5 ns na wiadomość, ale parkowanie nie wymaga procesowego odświeżenia.

Asymetryczny schemat oszczędza dwie bariery pamięci na każdą wiadomość, a koszt ponosi wyłącznie przy faktycznym parkowaniu. Przy niskim współczynniku parkowania jest szybszy (scenariusze przepustowości: −25% do −44%), ale przy gęstym parkowaniu ustępuje 1,5–1,6-krotnie (forma ping-pong o pojemności 1). Dlatego domyślna wartość dla ograniczonych punktów końcowych: `cap <= ASYNC_SC_MAX_BOUND` (256) → SC, `cap > 256` oraz nieograniczone punkty końcowe → domyślny asymetryczny protokół platformy; `Multiplex` wybiera stronę każdego strumienia według jego pojemności. Scenariusze `chan/rt_*_park` zawierają wiersze porównawcze `_asym`, scenariusze `chan/rt_*_b100` zawierają wiersze porównawcze `_sc`, a `./tool/benchGuard.js` zabezpiecza oba krańce tej reguły, korzystając z ich mediany stosunków.

### Selekcja

`Select::new(mode)` tworzy selektor, a `add` zwraca `Result<usize, SelectError>`; w przypadku sukcesu zawiera numer gniazda; `remove` cofa rejestrację, a `active_cnt` zlicza zarejestrowane kanały. Ten sam punkt odbiorczy zajmuje co najwyżej jedno gniazdo w selektorze; punkt odbiorczy z pojedynczym oczekującym (SPSC/MPSC) może być w danym momencie powiązany tylko z jednym selektorem; naruszenie któregokolwiek z tych ograniczeń skutkuje zwróceniem `SelectError::AlreadySelected`, a istniejące powiązanie pozostaje bez zmian. Punkty odbiorcze z wieloma oczekującymi (MPMC) mogą być współdzielone przez wiele selektorów. Selektor może zarejestrować co najwyżej `sel_state::SLOT_CAP` gniazd; w przypadku przekroczenia tej liczby `add` zwraca `SelectError::Full`; odrzucone wywołanie `add` nie zmienia bitmapy gotowości, a koszt rejestracji nie zależy od liczby już zarejestrowanych kanałów.

Blokowe oczekiwanie: `try_select`, `select`, `select_timeout`; asynchroniczne: `select_async`, `select_with_timer`; `select_timeout_async` pod `rt` ponownie używa koła czasowego. `Rr`, `Rand`, `Bias` w `SelectMode` określają kolejność skanowania, gdy wiele kanałów jest gotowych jednocześnie.

`SelectToken::slot_idx` odczytuje numer slotu, `recv` pobiera wiadomość z odpowiedniego odbiornika; zniszczenie niezużytego tokenu zwalnia zarezerwowany slot.

`state` zwraca obiekt `sel_state::SelState` wspólny dla selektora i poszczególnych kanałów; inne wątki mogą go użyć do obserwacji stanu oczekiwania (`is_waiting_sc`), ponieważ sam selektor nie jest współdzielony między wątkami.

Gdy wszystkie odbiorniki mają ten sam typ, można użyć `TypedSelect`: w sygnaturze utrwala on typ odbiornika, a w czasie wykonania działa jako `Select` w trybie `SelectMode::Rr` — sloty, maska bitowa, skanowanie zgodnych typów i protokół budzenia są identyczne; parametr typu służy wyłącznie do odrzucania w czasie kompilacji odbiorników o niepasującym typie. Interfejs jest taki sam jak w `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; w trybie `rt` dostępny jest również `select_timeout_async`. `TypedToken::slot_idx` zwraca numer slotu, a `recv(&R)` pobiera wiadomość.

Poniższa demonstracja odpowiada `examples/typed_select.rs`:

```rust
//! Demonstracja użycia `TypedSelect` o stałym typie na kanałach tego samego rodzaju.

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

`Multiplex::new()` tworzy wielostrumieniowy demultiplexer izomorficzny; `bounded_tx` i `bounded_tx_with_weight` podłączają nadajniki i zwracają `MTx`. Blokowe opróżnianie: `try_recv`, `recv`, `recv_timeout`; asynchroniczne: `recv_async`, `recv_with_timer`; `recv_timeout_async` pod `rt` ponownie używa koła czasowego. Każdy kanał w każdej rundzie opróżnia co najwyżej tyle wiadomości, co jego waga; `DEFAULT_WEIGHT` wynosi 128.

### Kanał jednorazowy

`oneshot::channel()` zwraca `(OneshotTx, OneshotRx)`. Nadawca: `send(self, val)` może zostać wywołany tylko raz; odbiornica: `try_recv`, `recv`, `recv_timeout` umożliwiają blokujące odczyty, można ją też bezpośrednio traktować jako `Future` lub wywołać `recv_with_timer` w celu asynchronicznego oczekiwania; po włączeniu `rt` dostępne są dodatkowo `recv_timeout_async` i `bind_ui_wake`.

`OneshotPool::new(cap)` buforuje do `cap` rdzeni; `channel()` pobiera i zwraca po użyciu, kolejne zapytania najpierw reużyją rdzenie z cache.

### Broadcast zamknięcia

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` zwracają `CloseHandle` i odbiornik.

`CloseHandle` można klonować; `tx_cnt` zwraca liczbę pozostałych uchwytów, a `close` jawnie zużywa bieżący uchwyt; `is_closed` w uchwycie wysyłającym informuje, czy wszystkie punkty odbiorcze zakończyły pracę. Po zwolnieniu ostatniego uchwytu `recv` w punkcie odbiorczym zwraca błąd zamknięcia.

### Grupa oczekujących

`WaitGroup::new`, `with_data` i `with_threshold` tworzą grupę oczekiwania; `guard` tworzy `WaitGuard`, którego destruktor zmniejsza licznik o jeden; `set_threshold` dynamicznie dostosowuje próg budzenia; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` służą do sprawdzania stanu i oczekiwania; po włączeniu `rt` dostępna jest dodatkowo `bind_ui_wake`.

`InlineWaitGroup` przyjmuje próg jako stały parametr generic; oferuje `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; może być bezpośrednio osadzony w strukturze.

### Pomiar pamięci

`examples/mem_audit.rs` instaluje alokator liczący i wyprowadza trzy precyzyjne zdarzenia alokacji stosu dla każdego typu kanału: po konstrukcji, po nadaniu jednej wiadomości i po opróżnieniu – bloki zapasowe wciąż trzymane.

```sh
cargo run -p hio_chan --example mem_audit
```

Części inline są wyprowadzane osobno za pomocą `size_of`. Ograniczony pierścień i bloki wiadomości dominują po stronie stosu; uchwyty i tablice pasów dominują po stronie inline.

### Zjednoczone operacje i błędy

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` umożliwiają jednolite przetwarzanie końcówek tego samego typu w kodzie generycznym.

Błędy są rozróżniane według operacji: `TrySendErr` ma `Full`, `Closed`; `SendErr` oznacza, że wszyscy odbiornicy zamknęli; `SendTimeoutErr` ma `Timeout`, `Closed`; `TryRecvErr` ma `Empty`, `Closed`; `RecvErr` oznacza, że wszyscy nadawcy zamknęli; `RecvTimeoutErr` ma `Timeout`, `Closed`. Każdą pomyłkę nadawania można odzyskać wiadomość za pomocą `into_inner`.

## Szczegóły testów wydajności

${ ./bench/detail.md }
