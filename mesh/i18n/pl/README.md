# hio_mesh

Warstwa komunikacji międzyrdzeniowej w runtime hio, przeznaczona dla wielu rdzeni współdzielącej pamięci i runtime'ów z przypisaniem wątków do rdzeni. Dla każdej pary rdzeni utrzymuje skierowany kanał jedno-producentowy, jedno-konsumentowy, dla każdego rdzenia – skrzynkę przychodzącą, do której zewnętrzni producenci mogą pisać równolegle, a koordynację przebudzenia międzyrdzeniowego zapewnia krawędź snu.

Nad kanałami i skrzynkami odbiorczymi zaimplementowano trzy podsystemy: `SockDispatcher` rozdziela niepowiązane gniazda odebrane po stronie nasłuchu do poszczególnych rdzeni w zależności od obciążenia; `SpawnHub` tworzy skrzynki odbiorcze per rdzeń i dzieli je na workerów oraz klientów, a `SpawnClient::spawn_on` przesyła future `!Send` do wykonania na określonym rdzeniu; `Sharded<T>` przechowuje na dedykowanym wątku dla każdego rdzenia instancję usługi `!Send` i zapewnia punkt wejścia do wywołań między rdzeniami. `Sharded` korzysta bezpośrednio z wewnętrznego `SpawnInbox` i slotu budzenia `WakeSlot` dla każdej partycji, omijając `SpawnHub` oraz `WakeMatrix`. Wszystkie te ścieżki

## Główne cechy

- Opóźniona alokacja skierowanej macierzy SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` przydziela wyłącznie `core_cnt²` nagłówków `CachePad<LazySpscRing<T>>`, tablicę slotów alokuje dopiero przy pierwszym zapisie. Pary kierunkowe, które nie komunikują się, oraz nieużywana przekątna nie zajmują pamięci slotów. `CachePad` jest wyrównany do 128 bajtów na x86_64 i aarch64; sąsiednie pary kierunkowe nie konkurują o linie cache. Macierz jest `!Sync`, `split` wyciąga unikalny `CoreEndpoint` per rdzeń; punkt końcowy jest `Send`, ale `!Sync`, co gwarantuje, że każdy pierścień ma dokładnie jednego wątek-producenta i jednego wątek-konsumenta.
- Segregowana, bezsztuczna skrzynka odbiorcza MPSC: `MpscInbox<T>` przechowuje wartości bezpośrednio jako `hio_queue::MpscSeg<T>`, nie alokując pamięci przed pierwszym dodaniem do kolejki. Przy stabilnym ruchu bloki 64-slotowe są ponownie używane, z zachowaniem dwóch bloków zapasowych; pojedyncza wiadomość nie jest już opakowywana. Przy dodawaniu najpierw wykonuje się `pending_cnt.fetch_add(1, Release)`, a potem zapisuje wartość; ponowne sprawdzenie na granicy uśpienia nie przegapi elementów właśnie publikowanych. `try_pop` po pobraniu wykonuje `fetch_sub(1, Release)`, a napotkanie elementu zarezerwowanego, lecz nieopublikowanego powoduje wycofanie zamiast puste obracanie; `trim_spare` może zwrócić bloki zapasowe. Uchwyt producenta `MpscPush<'_, T>` oraz `InboxTx<T>` implementują `Sync`, umożliwiając współdzielony zapis wielu producentów. `InboxRx<T>` i `MpscInbox` dostarczają `recv_async` oraz `drain_async` bez próbkowania dzięki jednobajtowemu, bezblokowemu slotowi budzącemu `InboxWaker`.
- Krawędź snu dla przebudzenia: `CoreWakeGate<R>` koordynuje obie strony za pomocą czterech stanów: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; automat stanów ponownie wykorzystuje `hio_queue::SleepGate` i domyka wspólną krawędź Dekkera wraz z wykonawcą oraz innymi komponentami hio. Producent najpierw publikuje wiadomość, po wykonaniu `light_barrier` odczytuje stan; tylko wąska krawędź `CORE_SLEEPING -> CORE_PENDING` wywołuje `RemoteWake` wchodzące do jądra, a `CORE_NOTIFIED` ustawia się dopiero po akceptacji przez backend. Producent, który napotka `CORE_PENDING`, czeka, aż przyznanie się zakończy – nie potraktuje niezrealizowanego przyznania jako powiadomienia; przy niepowodzeniu przebudzenia krawędź wraca do `CORE_SLEEPING`, następny producent (albo ponowna próba strony wywołującej) ponowi przebudzenie. Konsument w `prepare_sleep` najpierw wchodzi w stan snu (ta operacja sama w sobie odświeża bufor zapisu całego procesu), a następnie ponownie sprawdza kolejkę – zwieszenie dozwolone jest tylko wtedy, gdy faktycznie nie ma pracy; po powrocie z uwieszenia wywołuje `finish_sleep`. `WakeMatrix<R>` utrzymuje dla każdego rdzenia niezależną, wyrównaną do wiersza bufora bramę; można ją utworzyć samodzielnie przez `new` albo współdzielić `CoreState` wykonawcy przez `new_with_state`.
- Zdalne wykonanie future `!Send`: ograniczenia `SpawnClient::spawn_on` to `F: AsyncFnOnce() -> T + Send + 'static` oraz `T: Send + 'static`. Środowisko domknięcia i wynik muszą być przekazywane między wątkami; future utworzone przez domknięcie w rdzeniu docelowym może być `!Send` i może przechowywać `Rc`, `Cell`, `RefCell`. Rdzeń docelowy wykonuje domknięcie po wejściu wątku do `CoreContext` i planuje future za pomocą `try_spawn_local`; paniki są przechwytywane i konwertowane do `MeshError::TaskPanicked`. Wynik zwracany jest przez `RemoteJoinHandle<T>`, który opiera się na bezblokadowym kanale o pojedynczej wartości `hio_queue::Oneshot`; rdzeń docelowy publikuje wynik bez blokady — oczekiwanie może odbywać się w rdzeniu źródłowym, trzecim rdzeniu lub na zewnętrznym wykonawcy. Odrzucenie uchwytu jedynie uwalnia oczekiwanie, nie przerywa zadania. Zadanie jest najpierw wstawiane do kolejki, a następnie budzone, dlatego `spawn_on` zwraca `(RemoteJoinHandle<T>, Result<()>)`: warstwa zewnętrzna informuje jedynie o braku wstawienia do kolejki, a wewnętrzna raportuje wynik wzbudzenia zadania już wstawionego do kolejki. W przypadku niepowodzenia wzbudzenia zwracany jest `MeshError::WakeFailed`; zadanie pozostaje w skrzynce odbiorczej, a uchwyt nadal jest ważny — wywołujący ponawia wzbudzenie za pomocą `SpawnClient::notify`, a następnie kontynuuje oczekiwanie na uchwyt w celu uzyskania wyniku, bez ponownego przesyłania i bez ryzyka utraty wyniku.
- Symetryczny kontener fragmentowany: `Sharded<T>` tworzy dla każdego rdzenia instancję usługi `!Send` na dedykowanym wątku; `invoke_on` / `invoke_on_all` / `map_reduce` wykonują wywołania między rdzeniami i agregują wyniki, a `stop` najpierw opróżnia kolejki zadań, po czym kolejno zwalnia zasoby. `invoke_on` wysyła tylko jedno wzbudzenie: po zapisaniu zadania do `SpawnInbox` danego fragmentu własny rootowy budziciel fragmentu jednocześnie oznacza docelowe Future i budzi pętlę. Pętla fragmentu i sygnał zatrzymania współdzielą ten sam wewnętrzny bezblokadowy slot wzbudzenia `WakeSlot`; przy zastępowaniu starego budziciela stary pojemnik jest jedynie dołączany do listy wycofanych zasobów i zwalniany dopiero przy destrukcji slotu. Punkt wejścia uruchomienia ma trzy poziomy: `start_with` uruchamia z parametrem jednostkowym, `start_with_arg` przyjmuje parametry per rdzeń, a `start_with_enter` po utworzeniu sterownika instaluje strażnika wejścia, który żyje wraz z wątkiem roboczym do jego wyjścia i obejmuje `init` oraz wszystkie wywołania; `start_with_enter_tick` sprawia, że wykonawca fragmentu odziedzicza skalę timerów z czasurunu wywołującego. `core_cnt`, `stop` i `stop_blocking` odpowiednio zwracają liczbę fragmentów oraz umożliwiają asynchroniczne lub synchroniczne zamknięcie.
- Dystrybucja gniazd: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ustala liczbę rdzeni, pojemność pierścienia, macierz wzbudzeń i strategię wyboru; `split` zwraca dla każdego rdzenia po jednym `SockCorePort`, współdzielone `Arc<CoreLoadTable>` oraz `Arc<WakeMatrix<R>>`. `CoreLoadTable` zawiera dla każdego rdzenia wyrównany do linii pamięci podręcznej `AtomicU32`. `SelectPolicy::PowerOfTwo` wykonuje jedynie dwa odczyty relaksacyjne i w czasie stałym wybiera docelowy rdzeń; `RoundRobin` używa prywatnego dla portu licznika; `LeastLoaded` wykonuje skanowanie liniowe. Źródłem losowości jest `fastrand::Rng`, a ziarno jest podawane przez wywołującego. Każda dystrybucja najpierw rezerwuje docelowy slot obciążenia za pomocą `OwnedConnGuard::acquire`; przy przepełnieniu pierścienia, anulowaniu lub zamknięciu operacja jest automatycznie cofana wraz z destrukcją koperty. Rdzeń docelowy pobiera `AdoptedSock<S>` przez `try_recv_from` lub `drain_inbox`; licznik obciążenia pozostaje utrzymany przez cały czas życia gniazda, po zwolnieniu strażnika licznik danego rdzenia jest zmniejszany o jeden, a przy braku innych połączeń ulega zerowaniu. `dispatch_to` dostarcza dane bezpośrednio do zadanego rdzenia, a `try_recv_envelope_from` zwraca `SockEnvelope<S>` wraz ze strażnikiem; `new_from_remote_li` tworzy dystrybutor bezpośrednio na podstawie uchwytów wzbudzeń per rdzeń; `load_table` / `wake_gate` / `has_pending` służą wątkom roboczym do sprawdzania stanu.

## Rozkład plików

- `src/lib.rs`: deklaracje modułów, ponowne eksporty z korzenia crate, dokumentacja na poziomie crate oraz globalne ograniczenia lint.
- `src/error.rs`: poszczególne odnośniki błędów `MeshError` oraz alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` oraz punkt końcowy per rdzeń `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` oraz uchwyt producenta `MpscPush`.
- `src/wake.rs`: krawędź czterostanowa `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` oraz `RemoteJoinHandle` oparty na `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` — symetryczny kontener fragmentowany, zawierający dla każdego fragmentu skrzynkę odbiorczą, slot wzbudzenia, uzgodnienie uruchomienia, sygnał zatrzymania oraz cykl życia wątku roboczego; dolna granica stosu wątku roboczego jest zgodna z czasem ururunu.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` oraz `SelectPolicy`.
- `examples/spawn_dispatch.rs`: pełny pokaz zdalnego wykonania przyszłości `!Send` oraz dystrybucji gniazd per rdzeń.

## Użycie i interfejsy

Poniższy kompletny, działający przykład odpowiada plikowi `examples/spawn_dispatch.rs`:

```rust
//! Wykonanie future `!Send` na rdzeniu roboczym oraz rozdział gniazd między rdzeniami mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Rdzeń roboczy przyjęty zdalnie.
const SPAWN_CORE: usize = 0;

/// Liczba gniazd przekazanych rozdzielnikowi.
const CONN_CNT: usize = 16;

/// Liczba rdzeni objętych rozdzielnikiem.
const CORE_CNT: usize = 3;

/// Pojemność pierścienia: pomieści każde rozłożone gniazdo – brak cofnięć z powodu pełnej kolejki.
const RING_CAP: usize = CONN_CNT;

/// Budżet zadań i operacji na rundę dla wątku roboczego.
const BUDGET: usize = 32;

/// Symulowane gniazdo liniowe: nie jest `Copy`, więc przy rozdziale jest przenoszone jak prawdziwy deskryptor.
struct MockUnboundSock {
  /// Jedyny identyfikator zastępujący deskryptor pliku.
  fd_id: usize,
}

/// Deterministyczny adres strony zdanej wyprowadzony z identyfikatora gniazda.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Uchwyt przebudzenia podparty bezgranicznym kanałem.
///
/// Przebudzenie wysłane między ponownym sprawdzeniem snu a uwieszeniem pozostaje w kolejce, więc
/// wątek roboczy nie zablokuje się na już zaistniałym powiadomieniu.
#[derive(Clone)]
struct ParkWake {
  /// Przebudzenie uwieszonego wątku roboczego.
  tx: Sender<()>,
}

impl ParkWake {
  /// Utworzenie odbiornika trzymanego przez wątek roboczy oraz odpowiadającego mu uchwytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Utworzenie uchwytu dla rdzenia, który nigdy się nie wiesza.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Wybudziciel zadań lokalnych – zwalnia wątki oczekujące z uwieszenia.
struct ThreadWake {
  /// Wątek zablokowany w `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Napędzanie `fut` do zakończenia na wątku wywołującym.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Wyczerpywanie zadań pochodnych i lokalnych na jednym rdzeniu, dopóki nie ustawiono `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` najpierw wykonuje oczekujące zadania, a następnie – pod pełną barierą bramy snu –
    // ponownie sprawdza skrzynkę i lokalną kolejkę, dopiero potem dozwala się uwiesić.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Wykonanie future `!Send` na `SPAWN_CORE` i oczekiwanie na wynik.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Wewnętrzny raport wyniku wzbudzenia zadania już wstawionego do kolejki; nawet gdy konieczne jest ponowne wzbudzenie, uchwyt nadal pozostaje ważny.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dwie zmienne lokalne `Rc<Cell>` czynią ten future `!Send`; obie są tworzone i używane
      // wyłącznie na rdzeniu roboczym – nigdy na wątku wywołującym.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Zwolnienie uwieszonego wątku roboczego, by jego pętla mogła zobaczyć flagę stopu.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Rozłożenie symulowanych gniazd strategią podwójnego losowania i sprawdzenie zwolnienia obciążenia.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Rdzeń 0 pełni rolę akceptora: każde gniazdo jest wybierane strategią
  // podwójnego losowania i przenoszone przez skierowany pierścień docelowego rdzenia.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Każdy port wyczerpuje gniazda przeznaczone dla własnego rdzenia.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Porzucenie przyjętych gniazd zwalnia wszystkie strażniki i zeruje tabelę obciążenia.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Tło projektowe

Komunikacja międzyrdzeniowa ma dwa popularne podejścia: współdzielenie jednej globalnej kolejki albo budowanie odrębnych kanałów dla każdej pary rdzeni. Kolejka globalna wymaga synchronizacji globalnej – im więcej rdzeni, tym silniejsza rywalizacja; kanały niezależne ograniczają rywalizację do pary rdzeni, ale pamięć slotów dla `core_cnt²` pierścieni może znacznie przekraczać faktyczny wolumen komunikacji. `hio_mesh` zachowuje bezlutowość kanałów niezależnych, jednocześnie przesuwając alokację slotów na pierwszy zapis: koszt stały to jedynie `core_cnt²` głów pierścieni i `core_cnt` bram przebudzenia, a koszt rzeczywisty rośnie wraz z liczbą aktywnych par skierowanych. Nieaktywna para rdzeni nie alokuje slotów i nie generuje rywalizacji wierszy bufora.

Projekt krawędzi snu uwzględnia asymetrię kosztów po obu stronach. Producent przy każdej wiadomości wykonuje tylko jedno `light_barrier` i jedno odczytanie stanu – rdzeń w stanie `CORE_RUNNING` lub `CORE_NOTIFIED` nie wywołuje żadnego systemowego wywołania; konsument przy każdym uwieszeniu wykonuje tylko jedno `heavy_barrier`, a ponowne sprawdzenie kolejki po wejściu w stan snu domyka okno utraconego przebudzenia. Tylko producent, który przyznał przejście z `CORE_SLEEPING` do `CORE_PENDING`, wywołuje przebudzenie backendu, a `CORE_NOTIFIED` jest publikowane dopiero po jego akceptacji; w razie niepowodzenia krawędź wraca do `CORE_SLEEPING`, a kolejne powiadomienie producenta ponowi próbę przebudzenia. Producent, który napotka w-transit `CORE_PENDING`, poczeka na zakończenie przyznania, zanim podejmie decyzję – tym samym nie może wystąpić sytuacja, w której przyznanie, nigdy nie dostarczone, zostałoby potraktowane jako powiadomienie. Bramy są wypełniane osobno na każdy rdzeń i wyrównywane do wiersza bufora, więc powiadomienie od jednego producenta nie unieważnia stanu snu sąsiedniego rdzenia.

Umieszczanie gniazd korzysta ze stochastycznego wyboru kwadratowego: przy każdej operacji odczytywane są jedynie luźne liczniki dwóch rdzeni i wybierany jest lżejszy; nie jest potrzebna blokada globalna, ani atomowy snapshot wszystkich rdzeni. Liczniki w `CoreLoadTable` są od siebie niezależne; wynik wyboru jest jedynie podpowiedzią o umieszczeniu, a nie punktem synchronizacji. Poprawność gwarantuje `OwnedConnGuard` – pełny pierścień, odwołanie i zamknięcie precyzyjnie cofają jedno zajęcie przy destrukcji koperty. Stan selektora pozostaje na lokalnym rdzeniu wraz z portem; `PowerOfTwo` i `RoundRobin` działają w czasie stałym, `LeastLoaded` skanuje liniowo.
