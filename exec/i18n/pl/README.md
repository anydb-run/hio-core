# hio_exec

Jądro harmonogramowania single-core w hio. Jeden wątek OS-owy monopolizuje jeden rdzeń wykonawczy – zadania, kolejka gotowości, koło czasowe i pula blokująca należą wyłącznie do tego wątku. Gorący ścieżka harmonogramowania jest wolna od blokad i nie emituje instrukcji atomowych.

Udostępnia warstwie wyższej trzy rzeczy: tworzenie i wzbudzanie zadań, wzbudzanie zadań w terminie, przekazywanie wywołań blokujących do wątków poza-rdzeniowych. Zdarzenia ukończenia są dostarczane przez sterownik strony wywołującej, więc to samo jądro działa zarówno na rzeczywistym sterowniku platformy, jak i na deterministycznym backendzie testowym opartym wyłącznie na pamięci.

## Testy wydajności

${ ./bench.md }

## Kluczowe cechy

- Przesunięte zliczanie odwołań: 56-bajtowy nagłówek zadania używa zwykłego zliczenia w wątku właścicielskim; jedynie sklonowany między-rdzeniowo wzbudnik korzysta ze zdalnego zliczenia – lokalne wzbudzenie, klonowanie i zwalnianie to zwykłe odczyty i zapisy.
- Slab zadań paginowany: pięć klas rozmiarowych od 128 do 2048 B, wyrównanie 16 B, pokawałkowane z 16-KiB stron; każdy rdzeń buforuje swobodne bloki, hot-path pochodzenia i ukończenia nie emituje instrukcji atomowych, adres pozostaje niezmienny w trakcie życia zadania; gdy wszystkie bloki całości strony zostaną zwrócone, strona jest natychmiast przekazana globalnemu allocatorowi; klasa rozmiarowa nieużywana przez pełny tak 1 Hz również odpiera buforowane bloki do strony, dzięki czemu wolny rdzeń nie trzyma pamięci przez dłuższy czas. Future wymagające wyrównania powyżej 16 B cofa się do niezależnego alokowania w stogu.
- Zero-atomic root wake: waker future'a głównego `block_on` przechowuje licznik referencji i bit wzbudzenia w zwykłej komórce wątku właściciela; lokalne wzbudzenie, klonowanie i zwolnienie nie emitują instrukcji atomowych; tylko waker sklonowany do innego wątku zostaje podniesiony do silnej referencji i sygnalizowany przez pole atomowe do pętli. Wzbudzenie międzyrdzeniowe jest emitowane przez bezblokadkowy slot hooka, bez blokad przy każdym wzbudzeniu; przy sygnale zamknięcia najpierw czeka się na wyjście w locie sygnałów międzyrdzeniowych, następnie pozostałe lokalne referencje są przeliczone na licznik silnych referencji, a opóźniony waker jest zwalniany przez ostatni wątek go uwalniający.
- Single-entry loop: wykonawca w każdej rundzie wykonuje tylko jedno wejście w kontekst; bilety wzbudzenia, postępowanie czasu i sterowanie zadaniami współdzielą ten sam stan wejścia; runda bez timerów opiera się na leniwym próbkowaniu zegara co 64 takty, puste lub czysto lokalne pętle nie wywołują zegara w każdej rundzie.
- Adaptive spinning sterowane zdalnym wzbudzeniem: budżet parkowania resetuje się do `SHORT_SPIN_CNT` tylko gdy międzyrdzeniowo wrócił bilet lub future główny zaobserwował wzbudzenie zdalne; każdy spin, który nie doczeka się pracy, jest halowany. Czysty single-core I/O loop dzięki temu ma zero spinów przed wejściem w wait kernela, a przy burstach zdalnego producenta łapie najbliższe kolejne wzbudzenie.
- Zadania nie trzymają referencji: zadanie wyprowadzone przez kontekst rdzenia zapisuje tylko numer kontekstu, wskaźnik skrzynki pocztowej i pokolenie, co eliminuje po jedno zliczenie referencji przy utworzeniu i zwolnieniu; bilety międzyrdzeniowe trafiają bezpośrednio do tej skrzynki, bez skanowania globalnego rejestru. Skrzynka jest powtarzana per pokolenie, przestarzałe bilety zwracane są nadawcy, więc opóźniony waker nie zapisze się do nowego kontekstu.
- Kolejka gotowości bez alokacji: 2 KB stałego pierścienia stale zamieszkałego w cache L1, plus jedno ostatnio wzbudzone gniazdo i inwazyjna lista przepełnienia wzruszająca pola nagłówka zadania – po opadnięciu szczytu kolejka wraca do stałego przydziału.
- Synchronizacja w stałym czasie: czteropoziomowe koło czasu z bitmapą 64 slotów zajmuje łącznie 4 KB; następny termin jest wyliczany jednorazowo przez rotację bitmapy i zliczanie zer na końcu, a wszystkie puste sloty są pomijane; dodatkowo dostępny jest niezależny `TimerSlot`, który można przeinstalować w miejscu i anulować. `with_tick_ns` pozwala zmienić jednostkę na 250 µs lub 500 µs; czteropoziomowy układ 64 slotów i zajętość 4 KB pozostają bez zmian, a maksymalny czas reprezentowany przez pełne koło skraca się wraz ze zmniejszeniem jednostki; terminy subjednostkowe są obsługiwane przez precyzyjną szlakę nanosekundową – dopóki termin nie nadejdzie, lista powiązana pozostaje nienaruszona; przy kaskadowaniu między poziomami cała lista wygasłych elementów jest zbiorczo redystrybuowana, a w obrębie tego samego slotu utrzymywana jest kolejność FIFO. Zbiorcze anulowanie wykonuje jedno ponowne obliczenie dopiero po usunięciu bieżącej najmniejszej wartości, unikając ponownego skanowania po jednym.
- Leniwy zegar systemowy i hak po przebudzeniu: `now_ns` / `now_ms` odczytują monotoniczny zegar buforowany przez wykonawcę w każdej rundzie; `wall_clock_us` / `wall_clock_ms` dzięki leniwemu kalibrowaniu unikają częstych wywołań systemowych `clock_gettime`; `register_wake_hook` umożliwia pulom połączeń lub maszynom stanów rejestrowanie niskoobciążonych funkcji zwrotnych wywoływanych po powrocie z przebudzenia przez jądro.
- Kolejkowanie grupowane z wagami: grupy pomocnicze wybierają element o najmniejszym przeskalowanym wirtualnym czasie wykonania; przeliczanie udziałów zastąpiono preobliczonymi odwrotnościami w reprezentacji stałoprzecinkowej – jedno mnożenie z akumulacją i jedno przesunięcie w prawo wystarcza do rozliczenia, bez dzielenia całkowitoliczbowego; każde odpytywanie rozlicza się na podstawie różnicy zegara systemowego, a pojedyncze rozliczenie jest ograniczone do współdzielonego kwanta czasu; czas, w którym wątek rdzenia jest przejmowany przez system operacyjny, nie jest zaliczany do przejętej grupy; prawdziwe blokowanie wewnątrz `poll` również jest rozliczane jako jeden kwant, ponieważ zajmuje ono cały rdzeń, a zadania blokujące powinny być obsługiwane przez pulę zadań blokujących; rdzenie, które nigdy nie używają grup pomocniczych, całkowicie pomijają resetowanie stanu bezczynności.
- Odzyskiwanie swobodnej pamięci: hook odzysku 1 Hz postępuje wraz z pętlą; tablica slotów, pula buforów lub sterownik mogą w ten sposób zwrócić swobodną pamięć fizyczną, bez dedykowanego zadania timera; hooki są przechowywane w gęstej tablicy slotów z generacjami, odwołanie i odczyt stanu są stałoczasowe; snapshot takty ponownie używa tego samego bufora, stabilny runtime nie alokuje już; swobodne klasy rozmiarów w tablicy slotów zadań są również przypięte do tego taktu, a czas następnego odzysku jest wliczany do limitu parkowania tylko gdy istnieją faktycznie buforowane bloki.
- Leniwe startowanie puli blokującej: dopiero pierwsze zadanie blokujące tworzy wątek roboczy, po przekroczeniu czasu bezczynności wątek sam się zamyka; rdzeń nieużywający funkcji blokujących nie zostawia żadnych wątków; wynik jest zwracany przez bezblokadkowy kanał jednowartościowy, strona oczekująca przy polling nie blokuje, anulowanie i zamknięcie puli przekładają się na wyraźny błąd.
- Uporządkowane zamknięcie: wykonawca najpierw zamyka wzbudnik główny, następnie anuluje aktywne zadania, czyści koła czasowe, scala wątki robocze, a na końcu zwalnia sterownik – spóźnione wzbudzenie uderzy jedynie w już zamknięty sygnał.
- Podwójny szyn `no_std` + `alloc`: domyślny feature `std` dostarcza systemowy zegar, pulę blokujących wątków i konwersję błędów standard library; po wyłączeniu domyślnych cech, jądro harmonogramowania, koło czasowe i skrzynka biletów kompilują się kompletnie, stan lokalny jest obsługiwany przez zjednoczony interfejs slotów; platformy bare-metal mogą zarejestrować callback „bieżący numer rdzenia + wskaźnik slotu per rdzeń" przez `register_bare_tls_hook`, gdy brak rejestracji, fallback na wbudowany statyczny slot rdzenia 0.

## Układ plików

- `src/lib.rs`: przegląd na poziomie pakietu i eksport interfejsów publicznych.
- `src/task/`: nagłówki zadań, odliczanie referencji z przesunięciem, maszyny stanów i surowe uchwyty zadań.
- `src/slab.rs`: buforowane sloty zadań klasyfikowanych wg rozmiaru na rdzeń, podział na bloki o stronie 16 KiB i odzyskiwanie na poziomie stron.
- `src/tls.rs`: ujednolicone sloty stanu lokalnego na rdzeń, dane lokalne wątków gospodarza i wywołania zwrotne slotów surowych.
- `src/cold_mutex.rs`: wzajemne wykluczanie ścieżek zimnych: `Mutex` wątku gospodarza lub surowa blokada spinująca jednego bajtu.
- `src/portable.rs`: tłumienie paniki, terminacja przy przepełnieniu licznika referencji i wycofanie przez oddanie zasobów.
- `src/waker.rs`: dwutorowa tabela przebudzeń, wypożyczone przebudziciele i skrzynki odbiorcze biletów między rdzeniami.
- `src/queue/`: pierścień gotowości, lista przepełnień, budżet kooperacyjny i kontekst rdzenia.
- `src/sched/`: kooperatywne przejmowanie priorytetu na kwanty czasu oraz kolejki o ważonej sprawiedliwości (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: koło czasowe, prymitywy uśpienia i przekroczenia czasu, timery okresowe, `TimerSlot` możliwy do przeładowania w miejscu, hak odzyskiwania co 1 Hz (`ReclaimSlot`) oraz hak po wybudzeniu.
- `src/blocking.rs`: pula wątków blokujących tworzona na żądanie, zamykana przy bezczynności (tylko `std`).
- `src/blocking_job.rs`: jednostka erazji typów dla zadań blokujących, slot na pojedynczy wynik oraz `BlockingHandle` (tylko `std`).
- `src/stack.rs`: obliczanie dolnej granicy stosu wątku roboczego (`worker_stack_byte`, tylko `std`).
- `src/exec/`: pętla wykonawcy, zegar systemowy i kolejność zamykania.
- `src/step.rs`: mostek nieblokującego sterowania pojedynczym krokiem, przeznaczony dla pętli zdarzeń hosta (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: `CoreState` – bramkowanie krawędzi uśpienia rdzenia w trzech stanach oraz `TaskWakeRef` – bezatomowy, bezpośredni uchwyt wybudzania.
- `src/ui_wake.rs`: mostek `UiWakeBridge` do wybudzania interfejsu użytkownika hosta z łączeniem krawędzi między wątkami.
- `src/join.rs`: uchwyty łączenia zadań i rozszerzenia wyników.
- `src/comb.rs`: operacje `join`, `try_join`, `select` i `Either` bez alokacji.
- `src/error.rs`: przyczyny niepowodzenia zadania.
- `examples/exec_loop.rs`: pełny przykład: zadania pochodne, oddawanie zasobów, synchronizacja, blokowanie i czyszczenie przy zamykaniu.

## Użycie i interfejs

```rust
//! Napędzanie `Executor` na deterministycznym backendzie mock: pochodzenie zadań,
//! współdzielone yield, oczekiwanie na sleep, interval i timeout, offload zadanego
//! blokującego closure, montowanie hooka odzysku 1 Hz oraz demonstracja anulowania
//! zadań w tle przy destrukcji wykonawcy.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Liczy odebrane takty odzysku.
struct TickHook {
  /// Liczba otrzymanych taktów.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Ustawia flagę, gdy jego future zostanie porzucony.
struct DropProbe {
  /// Flaga współdzielona z wątkiem głównym.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstracja zebranych wartości.
struct Summary {
  /// Wynik pochodzonego zadania, czytany przez `JoinResultExt`.
  joined: u32,
  /// Wynik zadania pochodzonego przez wolny entry point.
  nested: u32,
  /// Wynik offloadowanego blokującego closure.
  offloaded: u32,
  /// Liczba otrzymanych taktów odzysku podczas snu future'a głównego.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Pochodzone zadanie yielduje trzy razy przed wyprodukowaniem wartości.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Wolny entry point wskazuje na kontekst wejścia bieżącego wątku.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokujące closure jest wykonywane poza rdzeniem, a wynik zgłaszany przez pętlę.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Jeden tick per cykl, dostarczany przez to samo 4-KB koło czasowe.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Wewnętrzny sleep przekracza termin, więc w wyścigu timeout wygrywa.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Anulowane zadanie raportuje anulowanie zamiast wartości.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Po symulowanym zegarze przekroczeniu interwału hook 1 Hz zostaje wywołany.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Zadanie w tle parkuje tutaj; porzucenie wykonawcy je anuluje.
    // Sonda jest zapanikowana przez future, więc niepróbkowane zadanie nadal ją porzuca.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Pełną demonstrację patrz w `examples/exec_loop.rs`, uruchamianą na deterministycznym backendzie testowym.

## Interfejs

### Wykonawca

W trybie `std` `Executor<D, C = SystemClock>` domyślnie wiąże się z zegarem systemowym, łącząc kontekst jednego rdzenia z jednym sterownikiem; w środowisku bez systemu operacyjnego `not(feature = "std")` nie ma zegara systemowego, dlatego `Executor<D, C>` musi jawnie określić typ zegara. Jedna implementacja generyczna obsługuje oba warianty budowania, a kolejność pętli i zamykania jest zapisana tylko raz.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: konstruują instancję odpowiednio z zegarem systemowym (domyślnym lub z określoną skalą taktu koła), zegarem samego sterownika lub dowolnym zegarem; `new` i `with_tick_ns` są dostępne tylko w trybie `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: pobierają sterownik, kontekst rdzenia, uchwyt wybudzania pętli, wchodzą w kontekst lub uzyskują bramkę krawędzi uśpienia `CoreState` dla danego rdzenia.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: tworzą zadania w domyślnej grupie lub w określonej `SchedGroup` oraz ustawiają lub odczytują udział grupy w harmonogramie.
- `spawn_blocking`, `set_blocking_cfg`: przesyłają domknięcia blokujące i ustawiają ich konfigurację przed utworzeniem puli; obie funkcje istnie
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: Instaluje lub odczytuje budżet odpytywania; `PollBudget` dzieli się na budżet dla zadań kooperacyjnych oraz budżet dla odpytywania w trybie zajęcia w przestrzeni użytkownika. `from_mode` mapuje `PollMode::BusyPoll` na okno samoodpytywania nieprzekraczające `MAX_BUSY_POLL_US` (50 µs), podczas gdy pozostałe strategie oczekiwania zachowują budżet przerwaniowy; `set_backoff_from_profile` zapisuje głębokość samoodpytywania i zwalniania z profilu sprzętowego w globalnej konfiguracji wycofywania.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: Dodaje lub usuwa haki odzyskiwania o częstotliwości 1 Hz lub wywołania zwrotne przebudzenia uruchamiane po powrocie z oczekiwania blokującego.
- `set_ui_wake`, `clear_ui_wake`: Instaluje lub odinstalowuje `UiWakeBridge`, który podczas zdalnego przebudzenia scala sygnały wyzwalające pętlę zdarzeń interfejsu użytkownika hosta i automatycznie ponownie ustawia zapadkę krawędziową na początku każdego `poll_step`.
- `block_on`: napędza future główny. W każdej rundzie najpierw czyści międzyrdzeniowe bilety, postępuje koło czasowe i takty odzysku, wykonuje jedną rundę budżetu współdzielonego; single-core fast path wchodzi bezpośrednio w kolejną rundę, gdy lokalna kolejka, oczekujące bilety lub wzbudzenie głównego mają jeszcze pracę, czeka dopiero gdy wszystkie trzy są puste. Bez timerów i gdy `has_dirty_reclaim()` drivera jest false, przekazuje `None` dla bezwarunkowego bloku, inaczej ograniczone oczekiwanie do najbliższego terminu. Lokalna pusta kolejka sprawdza tylko licznik długości, bez skanowania ringa gotowości. Runda bez terminów, bez hooka odzysku i bez brudnego drivera pomija odczyt zegara, odczyt zostaje na ostatnio postąpionej pozycji; relatywne terminy i cykliczne takty zamontowane później najpierw odświeżają odczyt zegarem, potem są rozstrzygane na czas absolutny. Reentrancja w own-driven future powoduje bezpośredni error.
- `poll_step`: W nieblokujący sposób wykonuje jedną rundę lokalnego budżetu; zbieranie operacji wejścia/wyjścia ściśle wykorzystuje `Duration::ZERO` bez blokowania wątku wywołującego i zwraca `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`, aby pętla zdarzeń interfejsu użytkownika hosta mogła zaplanować następny termin uruchomienia.
- Implementuje `Clock` i `LocalSpawn`; destruktor w ustalonej kolejności zamyka sygnał, anuluje zadania, scala wątki robocze i zwalnia sterownik.

`SystemClock` opiera się na `Instant`, odczyt to monotonne nanosekundy, wykluczające czas uśpienia systemu, dostępny tylko pod `std`. Na bare-metal stronie wywołującej przekazuje własny `Clock` przez `with_clock`.

### Kontekst rdzenia i zadania

`CoreContext` przechowuje kolejkę gotowości, tablicę aktywnych zadań, koła czasowe, między-rdzeniową skrzynkę odbiorczą biletów i pulę blokującą.

- `new`, `with_now_ns`: utworzenie od zera lub z podanym odczytem.
- `enter`: wchodzi do kontekstu do czasu destrukcji `CoreGuard`; `spawn` i `spawn_in` tworzą zadania w grupie domyślnej lub w grupie zadanej; `set_group_share` i `group_share` odczytują i zapisują udział grupy.
- `drive_budget`, `drive_until_idle`, `drain_remote`: wykonanie rundy budżetu kooperacyjnego, bieg do stanu bezczynności lub przetwarzanie wyłącznie biletów zdalnych.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: przesunięcie i zapytanie o oś czasu; `next_deadline_ns` odczytuje bufor odświeżany przy każdym dołączeniu, wycofaniu i przesunięciu – samo zapytanie nie używa koła czasu.
- `next_slab_reclaim_ns`: następny impuls 1 Hz odzyskiwania swobodnych slotów zadań, zwracany wyłącznie przy obecności buforowanych bloków; gdy wartość odczytu osiągnęła `u64::MAX` i kolejny impuls spowodowałby przekroczenie – zwraca `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` istnieją wyłącznie w trybie `std`.

Kolejka gotowości jest sterowana przez `CoreContext::drive_budget` i `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` i `clear` są wewnętrznymi szczegółami układu crate'u. `drive_budget` zwraca `DriveStat { polled, has_more }`. `COOP_BUDGET` to publiczny budżet kooperacyjny; pojemność pierścienia, limit kolejnych pobrań LIFO i stały kształt to wewnętrzne stałe układu crate'u, nieeksportowane pod zewnętrznymi nazwami.

- Wolne wejścia: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` – służą do rozdziału zadań oraz zapytywania lub dostosowywania wagi grupy w przyjętym aktualnie kontekście.
- Współdzielone oddawanie i przejmowanie czasu: `yield_now` zwraca `YieldNow`, oddając jedną iterację i przekazując reorganizację do kolejki FIFO; `maybe_yield` zwraca `MaybeYield` i oddaje czas tylko wtedy, gdy wyczerpie się kwota czasowa; `need_preempt`, `preempt_slice_ns` oraz `set_preempt_slice_ns` odczytują i konfigurowają współdzieloną kwotę czasową dla każdego rdzenia (domyślnie `DEFAULT_PREEMPT_SLICE_NS`).
- Grupy szeregowania ważone: `SchedGroup` (zawierający `DEFAULT`, `from_raw`, `as_u8` i `index`) identyfikuje numer grupy, której górna granica to `MAX_SCHED_GROUP`, a domyślna waga to `DEFAULT_SHARE`.
- Kombinatorzy bez alokacji: `join`, `try_join`, `select` oraz `Either` wykonują na stosie wywołującego współbieżne odpytywanie lub wyścig o stałej liczbie operandów.
- Uchwyty zadań: `RawTask` zapewnia szeregowanie, anulowanie, wybudzanie i łączenie na poziomie zadania; `TaskSched` to kontrakt szeregowania dołączony do zadania, `TaskHdr` to nagłówek zadania o stałym rozmiarze 56 bajtów, a `current_owner_id` zwraca identyfikator właściciela bieżącego wątku.

Join task oczekujące na `JoinHandle<T>` jest kładzione na FIFO-end przez completion notification zamiast najbliższego wzbudzenia slotu: tasks samej generacji zwykle kończą się w tej samej rundzie, uruchomienie joinera pierwsze tylko ponownie go zablokuje. `JoinHandle<T>` implementuje `Future<Output = ExecResult<T>>`, pod `std` ten alias to `io::Result<T>`, bare-metal to allocation-independent `hio_trait::IoResult<T>`; dostarcza `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` na wyniku dostarcza `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, umożliwiające rozróżnienie anulowania i panicu.

### Timowanie

`TimerWheel` to czteropoziomowe koło czasu z bitmapą; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` i `next_deadline_ns` obsługują montowanie, odwoływanie, przesunięcie i odczyt; `SLOT_CNT` i `WHEEL_SPAN` to wewnętrzne stałe układu crate'u, `NS_PER_TICK` to publiczna domyślna jednostka, a `NS_PER_TICK_NZ` to jej forma `NonZeroU64` używana przez konstruktor jednostki; `tick_ns` i `span_ns` raportują bieżącą jednostkę i maksymalny reprezentowany czas. `WHEEL_SPAN` jest zawsze liczony w jednostkach (2²⁴ takty), stąd `span_ns = WHEEL_SPAN × tick_ns`: domyślnie 1 ms daje ok. 4,7 h, 250 µs ok. 70 min, 125 µs ok. 35 min.

`sleep` i `sleep_until` zwracają `Sleep` z osadzonym `TimerNode` bez alokacji pamięci; węzeł jest inicjowany na miejscu już przy pierwszym odpytywaniu, dlatego wewnętrzne `future` są gotowe, a `Timeout`, który nigdy nie jest odpytywany, zapisuje jedynie opis terminu końcowego, nie tworząc węzła; `node` zwraca `None` przed pierwszym odpytywaniem. `timeout` i `timeout_at` zwracają `Timeout<F>`, a w przypadku przekroczenia czasu raportują `Elapsed`; `interval` zwraca `Interval`, a `tick` postępuje zgodnie z okresem, pomijając zalegające tiki. `Deadline` przyjmuje `Instant` (tylko `std`) lub wartość w nanosekundach. `TimerSlot` to wielokrotnie używalny slot timerowy, który można lokalnie ponownie uruchamiać za pomocą `arm`, `arm_after`, `rearm`, `rearm_after` i `disarm` oraz sprawdzać za pomocą `poll_elapsed`; ponowne ustawienie na ten sam termin końcowy jest operacją pustą.

`now_ns`, `now_ms`, `try_now_ns` i `try_now_ms` odczytują monotoniczny zegar w momencie wejścia do kontekstu; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` i `try_set_wall_clock_us` (tylko `std`) odczytują i zapisują leniwie kalibrowany zegar systemowy Unix.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` zarządzają hakami odzyskiwania o częstotliwości 1 Hz wchodzącymi do kontekstu, z okresem `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportuje liczbę węzłów uruchomionych podczas jednego kroku oraz liczbę wykonanych haków. `ReclaimId` przechowuje kontekst właściciela oraz klucz slotu z numerem generacji i jest typu `!Send`; `ReclaimSlot` w strukturze gospodarza zarządza idempotentnym rejestrowaniem i odinstalowywaniem za pomocą mechanizmu RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` oraz `WakeHookId` zarządzają niskokosztowymi wywołaniami zwrotnymi wykonywanymi natychmiast po powrocie z blokady jądra.

`WeakReclaim<T>` obniża `Rc<T>` do słabego odwołania przed rejestracją; rytm odzyskiwania nie przedłuża żywotności właściciela: w każdym takcie próbuje podnieść do silnego odwołania tylko raz, gdy właściciel został zwolniony, operacja staje się no-op, `is_alive` i `has_reclaim` zwracają `false`, dzięki czemu pętla bezczynności parkuje w nieskończoność. `new` opakowuje właściciela, `is_alive` bezpośrednio sprawdza żywotność.

Po osiągnięciu przez zegar wartości `u64::MAX` nie ma następnego tiku: zapytanie o termin końcowy odzyskiwania zwraca `None`, a uruchomienie jest traktowane jako brak terminu; pętla nie wykonuje pustego obrotu z zerowym przekroczeniem czasu, a haki nie są wykonywane wielokrotnie w każdej rundzie.

### Pula blokująca

Pula blokująca jako całość jest pod cecha `std`. `BlockingPool` tworzy pierwszy roboczy thread dopiero przy pierwszym `spawn`, threads przekraczające `idle_timeout` są bezczynnie same zamykane.

- `new(cfg)`, `with_wake(cfg, wake)`: tworzą pulę zgodnie z konfiguracją; druga wersja dodatkowo zawiera źródło wybudzania pętli.
- `spawn`: składa zamknięcie i zwraca `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: obserwacja liczników lub zamknięcie puli.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: domyślny limit to `DEFAULT_MAX_THREAD`, a domyślny czas bezczynności to `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` to hak wywoływany raz przed pierwszym zadaniem każdego wątku roboczego, domyślnie nie wykonujący żadnych operacji; platforma może go użyć do ustawienia powiązania z energooszczędnymi rdzeniami lub QoS w tle.
- `BlockingHandle` implementuje `Future<Output = io::Result<R>>`, oferując `is_finished`, `cancel` i `abort`; odrzucenie uchytu anuluje zadanie.
- `spawn_blocking`, `try_spawn_blocking` i `worker_stack_byte`: przesyłają domknięcia do bieżącego kontekstu lub obliczają dolną granicę stosu wątku roboczego (co najmniej 8 MiB, zgodnie z `RUST_MIN_STACK`).

### Wzbudzenie między-rdzeniowe i błędy

- `WakeDrainQueue` i `WakeReturn`: `WakeDrainQueue` to skrzynka odbiorcza biletów po stronie wątku właściciela, a `set_remote_wake` instaluje źródło wybudzania w pętli; `WakeReturn` to uchwyt producenta przekazywany wątkowi zdalnemu. Bilety między rdzeniami trafiają bezpośrednio do wskaźnika skrzynki odbiorczej zapisanego w zadaniu, bez przechodzenia przez żadne rejestry i bez blokowania; skrzynki odbiorcze są ponownie używane w ramach generacji, a bilety o niepasującej generacji są zwracane do nadawcy; po zniszczeniu kontekstu wracają do puli ponownego wykorzystania w procesie.
- `CoreState` i `TaskWakeRef`: `CoreState` enkapsuluje bramkowanie krawędzi spania między wątkami i udostępnia cztery stałe stanu: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` oraz `CORE_PENDING`; `TaskWakeRef` to 8-bajtowy, w pełni nieatomowy uchwyt bezpośredniego wybudzania, którego tworzenie, wybudzanie i zwalnianie po stronie wątku właściciela są nieatomowe.
- `UiWakeBridge`: integruje sygnały wybudzania między wątkami wokół platformowego `UiWakeAdapter`, udostępniając `new`, `adapter`, `is_armed` i `rearm_latch`.
- `BareCoreTlsSlot` i `register_bare_tls_hook`: dostępne tylko gdy `not(feature = "std")`, służą do publikowania statycznych slotów i haków dla każdego rdzenia na platformach bare-metal.
- `ExecError`: rozróżnia anulowanie zadania, panikę zadania, brak wykonawcy oraz zamknięcie wykonawcy; w środowisku `std` jest konwertowany na `std::io::Error`, a w środowisku bare-metal na `hio_trait::IoError`, przy czym konkretna przyczyna jest kodowana w polu oryginalnego kodu systemowego, dzięki czemu `JoinResultExt` nadal potrafi odróżnić anulowanie od paniki. `TaskWakeRef` zachowuje 8-bajtowy, zerowy uchwyt atomowy, a `TaskHdr` zachowuje 56 bajtów; oba są sztywno przypisane za pomocą kompilacyjnego `assert_size!`.

## Szczegóły testów wydajności

${ ./bench/detail.md }
