# hio_queue

Komponenty kolejek lock-free i pamięci współdzielonej międzyprocesowej w czasie wykonania hio. Oferują one ograniczony pierścień, przekazywanie o pojemności 1, nieograniczoną kolejkę segmentową oraz pierścień i slab z podziałem na strony na mapowanej pamięci współdzielonej. Strona budzenia zapewnia trójstanową flagę, backoff z uwzględnieniem topologii, oczekiwanie na adres w obrębie procesu oraz międzyprocesowe sterowanie futexami i wait-on-address.

Sama kolejka wykorzystuje wyłącznie operacje atomowe; zatrzymywanie i budzenie odbywają się przez systemowe wywołania platformy, a w systemach bez prymitywu oczekiwania na adres następuje cofnięcie do wewnątrzprocesowej tablicy kubełków zmiennych warunkowych. Wewnątrzprocesowe pierścienie, kolejkę jednokanałową i kolejki segmentowe ujednolica się na interfejsie `RawQueue`, dzięki czemu selektor i logika oczekiwania nie muszą rozróżniać konkretnego typu kolejki.

## Ocena wydajności

${ ./bench.md }

## Główne cechy

- Izolacja linii pamięci podręcznej: `CachePad` jest wyrównany do linii cache docelowej architektury (128 bajtów dla x86_64, aarch64, arm64ec i powerpc64); kursor producenta i konsumenta znajdują się w różnych liniach, co eliminuje fałszywe współdzielenie.
- Ograniczony pierścień: tablice slotów w `SpscRing`, `MpscRing` i `MpmcRing` są rozmieszczone zgodnie z logiczną pojemnością; numery biletów pomijają nieużywane pozycje końcowe każdej rundy, a producent w ścieżce szybkiej nie odczytuje kursora konsumenta. `SpscRing` i `LazySpscRing` obsługują wsadowe wpychanie i wyciąganie, `MpscRing` — wsadowe wyciąganie; `LazySpscRing` nie alokuje pamięci slotów przed pierwszym zapisem.
- Przekazywanie jednokanałowe: `OneSpsc` wykorzystuje pojedynczy slot i atomowe słowo stanu, natomiast `OneMpsc` i `OneMpmc` — dwa sloty oraz numery biletów; pojemność logiczna jest stała i wynosi 1, dane są przechowywane inline, bez alokacji pamięci na stercie.
- Kolejka segmentowa: pojemność `SpscSeg`, `MpscSeg` i `MpmcSeg` nie ma górnego limitu; komunikaty są organizowane w bloki, a odczytane bloki trafiają do puli zapasowej, dzięki czemu w stanie stabilnym alokator nie jest wywoływany powtarzalnie.

  Każdy slot w bloku posiada stany `WRITE`, `READ` i `DESTROY`; ostatni czytelnik odzyskuje cały blok.

  Producent przypisuje sobie numer biletu za pomocą CAS; producent, któremu przypadnie ostatni dostępny slot w bloku, instaluje blok następny przed zapisaniem wartości, dzięki czemu konsument podczas poszukiwania bloku następnego nie przeskoczy bloku już odzyskanego.

  Konsument w `MpscSeg` odczytuje wyłącznie opublikowane sloty; konsument w `MpmcSeg` najpierw przypisuje sobie numer biletu, a następnie czeka, aż odpowiedni producent zapisze wartość.

  Nieograniczona kolejka MPMC oferuje dodatkowo `MpmcShardSeg` z podziałem na korytarze według wątków producenta: każdy korytarz to niezależna kolejka segmentowa z własnym kompletnym protokołem odzyskiwania, dzięki czemu producenci i konsumenci nie konkurują o tę samą linię numerów biletów, a konsumenci skanują wyłącznie użyte korytarze na podstawie bitmapy `used`.

  Korytarze są instalowane na żądanie; każdy buforuje niewielką liczbę zapasowych bloków, a nieużywane korytarze nie alokują bloków komunikatów.
- Flaga budzenia: `AwakeFlag` utrzymuje trzy stany — `IDLE`, `NOTIFIED` i `AWAKE`; `mark_notified` zwraca bezpośrednio, gdy cel jest już rozbudzony, a gdy wykryje cudze budzenie w toku, najpierw czeka na jego zakończenie — w razie wycofania ponownie przypisuje flagę i inicjuje wywołanie systemowe. `reset_to_idle` konkuruje z budzeniem podczas powrotu do stanu uśpienia, co zapobiega utracie sygnału.
- Ujednolicona brama uśpienia: `SleepGate` łączy w jednym miejscu stan bramki, wypełnienie linii cache oraz pary `light_barrier` / `heavy_barrier`, udostępniając je selektorowi, rdzeniowi czasu wykonania i pętli UI. Stany to `IDLE`, `ARMED`, `PENDING` i `SIGNALED`: po przypisaniu flaga zatrzymuje się w `PENDING`, a dopiero po pomyślnym obudzeniu przechodzi do `SIGNALED`; w przypadku niepowodzenia wraca do `ARMED`. Dzięki temu strona widząca przypisanie w toku poczeka na jego zakończenie, zamiast traktować nieprzekazane budzenie jako powiadomienie. `AwakeFlag` po niepowodzeniu budzenia cofa bit `NOTIFIED`, aby ponowna próba nie została zablokowana przez znacznik z poprzedniej operacji.
- Przekazywanie jednorazowe: `oneshot` za pomocą jednego wywołania `fetch_or` publikuje wartość i budzi odbiorcę, który pobiera ją w jednym odczycie; asynchroniczny waker jest przechowywany inline, a powtarzane odpytywanie nie powoduje ponownego klonowania. Obsługiwane są asynchroniczne odpytywanie, odbiór nieblokujący, anulowanie po stronie odbiorcy oraz zamykanie na podstawie `drop`.
- Backoff i zatrzymywanie: `Backoff` i `BackoffCfg` postępują zgodnie z dwupoziomowym budżetem — obracanie w miejscu i oddanie czasownika; wartości domyślne są dobierane na podstawie architektury i liczby dostępnych CPU, a `set_cfg` pozwala nadpisać konfigurację globalną. Moduł `park` udostępnia wewnątrzprocesowe `wait`, `wait_timeout`, `wake_one` i `wake_all`, a także `Doorbell` z parami asymetrycznych barier.
- Interfejs surowej kolejki: `RawQueue` ujednolica operacje wpychania, wyciągania oraz zapytania o długość i pojemność; `RawSelectQueue` wykorzystuje `try_select` do pobrania tokena i `read_token` do przesunięcia elementu, a implementacja MPMC rezerwuje sloty na etapie selekcji.
- Sygnatura układu nagłówka pamięci współdzielonej jest obliczana lokalnie za pomocą FNV-1a; współdzielone pierścienie i slab nie korzystają z biblioteki haszującej. `ihash` służy wyłącznie do buforowania tablicy oczekiwania na semaforach nazwanych w systemie Windows.
- Oczekiwanie międzyprocesowe: `OsSharedPark` implementuje `SharedPark` z [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs); na macOS wykorzystuje `os_sync_wait_on_address`, a na Linuxie `FUTEX_WAIT_BITSET` oraz monotoniczny czas wygaśnięcia. `ShmParkTable` i `ShmParkCtx` umieszczają tablicę liczników oczekiwania w mapowanej pamięci współdzielonej i przeliczają przesunięcia względem adresu bazowego mapowania.
- Współdzielone pierścienie i slab: `ShmSpscRing` i `ShmMpscRing` reprezentują wewnętrzne wskaźniki jako przesunięcia bajtowe względem adresu bazowego mapowania, co pozwala dołączać je w różnych procesach pod różnymi adresami wirtualnymi; `ShmPagedSlab` zapewnia odczyt migawkowy za pomocą stałych stron, bitmapy i sekwencyjnych blokad generacyjnych (seqlock).

## Sterowanie funkcjonalnościami

- `default`: włącza jednocześnie `std` i `shm`.
- `std`: dodatkowo włącza `hio_trait/std`, `thiserror?/std`, `libc` oraz (wyłącznie dla celów Windows) `ihash`. Dodaje oczekiwanie na adres w obrębie procesu i dzwonek (`park`, `Doorbell`, `OsSharedPark`), przekazywanie jednorazowe `oneshot`, konwersję `ShmError` na `std::io::Error` oraz wykrywanie konfiguracji backoff na podstawie liczby CPU; tabela oczekiwania na semaforach nazwanych w Windows wykorzystuje `ihash`.
- `shm`: Wprowadzenie `thiserror`. Dodano `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` oraz `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Jednocześnie włączono `std`. Dodano lokalne dla wątków liczniki wycofywania i odczytów inflight (`spin_stat::Stats`, `take` i `record_*`), umożliwiające narzędziom pomiarowym przypisanie oczekiwania do konkretnego wątku; liczniki selektora znajdują się w `hio_chan::spin_stat`. Domyślnie wyłączone; po włączeniu każdy krok wycofywania dodaje kilka instrukcji.

Przy wyłączonym `std` (`--no-default-features`) cały pakiet kompilowany jest jako `#![no_std]` + `alloc`: pierścienie w procesie, kolejki jednokanałowe, kolejki segmentowane, `Backoff`, `AwakeFlag` oraz `ShmParkTable`/`ShmParkCtx` pozostają dostępne; faza oddawania czasu podczas wycofywania degradowana jest do `core::hint::spin_loop()`, a bariery korzystają z czysto sprzętowych `fence`; `park`, `Doorbell`, `OsSharedPark` oraz konwersja do `std::io::Error` zostają usunięte. Dodatkowe wyłączenie `shm` usuwa też pierścienie pamięci współdzielonej, slab pamięci współdzielonej, `ShmError` i zależność od `thiserror` — w takim przypadku drzewo zależności nie zawiera `std`, `libc` ani `windows-sys`.

## Układ plików

Tylko implementacje referencjonowane zewnętrznie przez ścieżkę zachowują `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); pozostałe moduły są prywatne, a elementy publiczne są eksportowane płasko z korzenia crate.

- `src/lib.rs`: Deklaracje modułów, bramkowanie cech oraz eksporty publiczne.
- `src/raw.rs`: Trait `RawQueue` i `RawSelectQueue`.
- `src/pad.rs`: Obudowa `CachePad` zapewniająca wyrównanie do linii pamięci podręcznej.
- `src/lap.rs`: Operacje na numerach biletów i mapowanie slotów w ograniczonym pierścieniu.
- `src/heap.rs`: Zmniejszanie partii zwalnianej pamięci w glibc, aby uniknąć wywoływania `malloc_trim` przy każdym zwolnieniu.
- `src/shm_util.rs`: Pomocnicze funkcje do wyrównywania, obliczania układu i weryfikacji granic obszaru współdzielonego.
- `src/spsc_ring.rs`: Ograniczony pierścień SPSC i wariant z leniwym alokowaniem.
- `src/mpsc_ring.rs`: Ograniczony pierścień MPSC.
- `src/mpmc_ring.rs`: Ograniczony pierścień MPMC.
- `src/turn_ring.rs`: Pierścień numerów biletów wspólny dla `MpscRing` i `MpmcRing`; typ wewnętrzny, nieeksportowany na zewnątrz.
- `src/seg_spare.rs`: Pula zapasowych bloków `SparePool` i protokół bloków `SpareBlock` dla kolejki segmentowanej; typy wewnętrzne.
- `src/one.rs`: Kolejki SPSC, MPSC i MPMC o pojemności 1.
- `src/seg_spsc.rs`: Nieograniczona segmentowana kolejka SPSC.
- `src/seg_mpsc.rs`: Nieograniczona segmentowana kolejka MPSC, pojedynczy łańcuch numerów biletów, globalny FIFO między producentami.
- `src/seg_shard.rs`: Mechanizm torów wspólny dla kolejk MPSC i MPMC: pamięć podręczna torów wątkowych, leniwe instalowanie tabeli, rywalizacja przy pierwszej instalacji, odzyskiwanie zapasowych bloków, skanowanie bitmapy i niszczenie (cecha `std`).
- `src/seg_mpsc_shard.rs`: Wariant nieograniczonej kolejki MPSC z podziałem na wątki producentów; każdy tor ma niezależną `MpscSeg`, FIFO w obrębie tego samego wątku, brak porządku między wątkami (cecha `std`).
- `src/seg_mpmc.rs`: Nieograniczona segmentowana kolejka MPMC, pojedynczy łańcuch numerów biletów, globalny FIFO między producentami.
- `src/seg_mpmc_shard.rs`: Wariant nieograniczonej kolejki MPMC z podziałem na wątki producentów; każdy tor ma niezależną `MpmcSeg`, konsument skanuje wszystkie tory; FIFO w obrębie tego samego wątku, brak porządku między wątkami (cecha `std`).
- `src/awake.rs`: Trzystanowy znacznik przebudzenia.
- `src/sleep_gate.rs`: Brama uśpienia `SleepGate`, zawierająca stan oczekiwania `PENDING`.
- `src/oneshot.rs`: Jednorazowa transmisja pojedynczej wartości: `OneshotTx`, `OneshotRx` oraz `oneshot` (cecha `std`).
- `src/backoff.rs`: Wycofywanie przez obracanie i oddawanie czasu.
- `src/park.rs`: Oczekiwanie na adres w obrębie procesu, przebudzenie i dzwonek (cecha `std`).
- `src/barrier.rs`: Bariery pamięci na granicy przebudzenia, podzielone na cztery grupy.
  - Pary asymetryczne: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Gdy Linux rejestruje przyspieszone `membarrier`, ścieżka krytyczna nie używa barier sprzętowych; w Windows stosuje się `compiler_fence` plus w ścieżce pobocznej `FlushProcessWriteBuffers`; `light_barrier_free` zgłasza, czy lokalna lekka połowa bariery nie wymaga bariery sprzętowej, umożliwiając wywołującemu wybór między dwoma protokołami.
  - Symetryczne SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - Pomocnicze sondowanie po RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Bariery zatrzymania: `park_fence`.
- `src/park_shared.rs`: Sterownik `SharedPark` między procesami (cecha `std`) oraz współdzielona tabela oczekiwania dostępna bez `std`.
- `src/shm_ring.rs`: Pierścienie SPSC i MPSC w pamięci współdzielonej (cecha `shm`).
- `src/shm_slab.rs`: Slab segmentowany w pamięci współdzielonej (cecha `shm`).
- `src/spin_stat.rs`: Lokalne dla wątków liczniki wycofywania i odczytów inflight (cecha `spin-stats`).
- `src/error.rs`: `ShmError` (cecha `shm`).

## Użycie i interfejsy

Kolejki pętlowe, jednokanałowe i segmentowane w obrębie jednego procesu implementują `hio_queue::RawQueue`. Metody końcowe do wpychania i wyciągania są `unsafe`: wywołujący musi zapewnić, że każda kolejka ma tylko dozwoloną liczbę producentów i konsumentów: w SPSC jeden producent i jeden konsument, w MPSC wielu producentów i jeden konsument, a w MPMC dowolna liczba. `len`, `cap`, `is_empty` i `is_full` to tylko do odczytu liczniki, które można bezpiecznie współdzielić. Oznaczenia `MultiProducer` i `MultiConsumer` informują, że kolejka dopuszcza wielu producentów lub konsumentów; kanały wyższego poziomu wykorzystują to do ograniczania klonowania uchwytów końcowych. `LazySpscRing` implementuje tylko `RawQueue`; pozostałe kolejki pętlowe o ograniczonej pojemności, jednokanałowe i segmentowane implementują również `RawSelectQueue`, umożliwiając selektorowi dwuetapowe pobieranie danych.

### Kolejki pętlowe o ograniczonej pojemności

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// BEZPIECZEŃSTWO: W tym przykładzie występuje tylko jeden producent i jeden konsument.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Pełną, działającą wersję można znaleźć w `examples/queue_basic.rs` (ilustruje ona zarówno przekazywanie jednokanałowe, jak i kolejki segmentowane).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` i `MpmcRing::new(cap)` tworzą kolejki o logicznej pojemności `cap`.

`SpscRing` i `LazySpscRing` udostępniają `unsafe push_batch` oraz `unsafe pop_batch`, a `MpscRing` udostępnia `unsafe pop_batch` (wywołujący musi być jedynym konsumentem). W SPSC `unsafe pop_batch_mapped` nadal przesuwa licznik konsumenta, nawet jeśli domknięcie mapujące zgłosi błąd panic; wyciągnięte sloty nie zostaną odczytane ponownie. Domknięcie mapujące nie może wywoływać tej samej pętli wielokrotnie. `LazySpscRing` nie alokuje tablicy slotów przed pierwszym zapisem; `is_allocated` informuje o tym stanie.

`MpscRing` i `MpmcRing` współdzielą wewnętrzną pętlę numerów biletów `TurnRing`, która lokalizuje sloty na podstawie numeru biletu. Używają znacznika `Release` do publikowania elementów oraz asymetrycznych barier (lekka bariera po stronie producenta, ciężka po stronie oczekującej), co współgra z wykrywaniem pustych kolejek przez selektor. Strona konsumpcyjna `MpscRing` zapisuje tylko własne słowa bufora i nie wykonuje operacji CAS.

### Przekazywanie jednokanałowe i kolejki segmentowane

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// BEZPIECZEŃSTWO: W tym przykładzie występuje tylko jeden producent i jeden konsument.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` i `OneMpmc::new()` nie przyjmują pojemności; ich logiczna pojemność jest stała i wynosi 1, a stan oraz sloty są zagnieżdżone bezpośrednio w strukturze.

`SpscSeg::new()`, `MpscSeg::new()` i `MpmcSeg::new()` tworzą kolejki o nieograniczonej pojemności. `push` nie zwraca błędu, ale jest `unsafe`, ponieważ wywołujący musi być jedynym producentem; `try_pop` również wymaga, aby wywołujący był jedynym konsumentem. `trim_spare` zwalnia bloki z puli zapasowej i zwraca ich liczbę.

### Wybudzanie, wycofywanie się i zatrzymywanie

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Nadawca: zwraca true, jeśli cel jest już wybudzony i nie potrzeba wywołania systemowego; jeśli wybudzenie w toku jeszcze się nie zakończyło, sam inicjuje wywołanie systemowe
let already_awake = flag.mark_notified();
// Pętla celu: publikuje IDLE i zwraca, czy istnieje konfliktujące wybudzenie
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Pełną, działającą wersję można znaleźć w `examples/wake_backoff.rs`.

`new` dla `AwakeFlag` zwraca stan `AWAKE`; `set_awake` czyści oczekujące powiadomienia, a `reset_to_idle` publikuje `IDLE` przed przejściem w stan uśpienia. `mark_notified` rejestruje wybudzenie i informuje, czy tym razem potrzebne było wywołanie systemowe: zwraca true, jeśli cel jest wybudzony; jeśli ustawiony jest tylko bit `NOTIFIED`, oznacza to, że wywołanie innego nadawcy wciąż jest w toku. Wtedy najpierw wykonuje się ograniczoną pętlę oczekiwania, aby ustąpić i poczekać na jego zakończenie. Jeśli cel przejdzie w stan `AWAKE`, powiadomienie uznaje się za dostarczone; jeśli żądanie zostanie wycofane, ponownie zgłasza się je i zwraca false, a wywołujący musi zainicjować wywołanie systemowe.

`BackoffCfg::new(spin_limit, yield_limit)` określa budżet; `Backoff::new` korzysta z bieżącej konfiguracji globalnej, `with_cfg` z jawnej konfiguracji, `with_profile` przyjmuje `HardwareProfile` i na jej podstawie wylicza głębokość pętli oraz czasu ulegania, a `for_selector_wait` służy do blokującego oczekiwania selektora. `spin`, `snooze` i `yield_now` kontynuują sekwencję, `is_done` informuje o wyczerpaniu budżetu, a `reset` rozpoczyna ją od nowa. `set_cfg` nadpisuje konfigurację na poziomie procesu, a `active_cfg` zwraca aktualnie obowiązującą konfigurację.

Moduł `hio_queue::park` udostępnia operacje `wait`, `wait_timeout`, `wake_one` i `wake_all` na `AtomicU32`. `Doorbell` oferuje `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` i `park_until`.

### Interfejsy surowych kolejek

`RawQueue` definiuje `Item` i `IS_BOUNDED` oraz udostępnia następujące metody:

- `unsafe try_push_ptr`: przenosi jeden element z wskaźnika; w przypadku sukcesu własność przechodzi na kolejkę.
- `unsafe try_push` i `unsafe try_push_one`: wpychają element na podstawie wartości; w przypadku niepowodzenia zwracają oryginalną wartość. Wywołujący musi być producentem dopuszczonym do tej kolejki. `try_push_one` wykonuje tylko jedno sprawdzenie: jeśli pętla jest pełna, natychmiast zwraca błąd i nie uruchamia pętli oczekiwania z dopuszczalnym opóźnieniem dla blokującego nadawcy. Jest to przeznaczone dla asynchronicznego wysyłania oraz `try_send`, które samodzielnie zarządzają budżetem ponowień.
- `unsafe try_pop` i `unsafe try_pop_final`: wyciągają element. Wywołujący musi być konsumentem dopuszczonym do tej kolejki; ta druga metoda służy do ponownej weryfikacji w ścieżkach oczekiwania i selekcji.
- `len`, `cap`, `is_empty` i `is_full`: zwracają odpowiednio długość i pojemność; w kolejkach o nieograniczonej pojemności `cap` zwraca `None`.

`RawSelectQueue` dodaje `Token` i `CLAIM_ON_SELECT` oraz udostępnia:

- `unsafe try_select`: próbuje wybrać następny element gotowy do odczytu i zwraca token; jeśli `CLAIM_ON_SELECT` ma wartość true, jednocześnie rezerwuje slot.
- `unsafe read_token`: usuwa element na podstawie tokena.
- `unsafe drop_token`: odrzuca nieprzeczytane tokeny zajmujące slot; należy go wywołać, gdy `CLAIM_ON_SELECT` ma wartość true.

`MpmcRing`, `OneMpmc`, `MpmcSeg` oraz `MpmcShardSeg` mają `CLAIM_ON_SELECT` ustawione na true, a pozostałe implementacje na false.

`CachePad<T>` wyrównuje wartości do granic linii cache; konstruowany przez `CachePad::new`, publiczne pola bezpośrednio przechowują wartość wewnętrzną.

### Oczekiwanie międzyprocesowe

`OsSharedPark` implementuje `wait_u32`, `wake_one` i `wake_all` z `hio_trait::SharedPark`. Na macOS symbol `os_sync_wait_on_address` jest rozwiązywany przez `dlsym`, na Linuxie używane są `FUTEX_WAIT_BITSET` i limit czasu zegara monotonicznego, a w Miri tablica wewnątrzprocesowa; w pozostałych systemach zwracany jest `Unsupported`. Tablica wewnątrzprocesowa grupuje wpisy w wiadra wg hasha adresu; `wake_one` budzi całe wiadro, pozostali oczekujący w wiadrze ponownie sprawdzają swoje wartości i w razie potrzeby ponownie wstrzymują — kolizje adresów nie powodują utraty budzenia.

`ShmParkTable<BUCKET>` to tablica liczników oczekiwania umieszczona w nagłówku obszaru współdzielonego, zawierająca `magic`, `region_hash` i `wait_cnt_li`; inicjalizację wykonuje `init_in_place(region_hash)`. W słowie każdego wiadra wyższe 16 bitów przechowuje epokę rotacyjną, a niższe 16 bitów liczbę oczekujących w bieżącej epoce. Oczekiwanie międzyprocesowe na Windows rotuje 16 nazwanych semaforów zgodnie z `epoch & 15`; różne adresy w tym samym wiadrze nie wzajemnie kradną sobie budzeń.

`ShmParkCtx::new(table, base_addr)` wiąże tablicę oczekiwania z bazowym adresem mapowania bieżącego procesu; `rel_offset` przelicza adres atomowy na przesunięcie wewnątrz mapowania. Na Windows kontekst ten przechowuje deskryptory nazwanych semaforów otwartych do oczekiwania międzyprocesowego; po zniszczeniu kontekstu wszystkie są zamykane przez `CloseHandle`, dzięki czemu nie ma już trwałego buforowania na poziomie procesu.

### Pierścień pamięci współdzielonej i struktury stronicowania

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

Pełną, działającą wersję można znaleźć w `examples/shm_ring.rs`.

Bazowy adres obszaru współdzielonego `ShmSpscRing` i `ShmMpscRing` musi być wyrównany co najmniej do 128 bajtów; `ShmRingHdr`, `ShmProducerLine` i `ShmConsumerLine` znajdują się odpowiednio na przesunięciach 0, 128 i 256. Typy elementów obu pierścieni muszą implementować `Copy`; `ShmPagedSlab` wymaga `ShmPlain`, czyli typu `Copy` bez paddingu i wskaźników, w którym każdy wzór bitów jest poprawny — obszarne są już typy skalarne i tablice. `usize` i `isize` są używane przy tej samej szerokości słowa po obu stronach; przy współdzieleniu międzyarchitektonalnym należy zastosować typy o stałej szerokości.

Struktury niestandardowe z `#[repr(C)]` można samodzielnie zaimplementować, o ile pola nie zawierają paddingu:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// BEZPIECZEŃSTWO: pola są ułożone ciasno, bez paddingu, wszystkie wzory bitów liczb całkowitych są poprawne.
unsafe impl ShmPlain for Row {}
```

Konstrukcja i dołączanie:

- `required_byte_len(cap)` zwraca dokładną liczbę bajtów.
- `init_in_slice` inicjalizuje strukturę w dopuszczalnym do zapisu wycinku.
- `unsafe init_raw` inicjalizuje strukturę na surowym wskaźniku do mapowania.
- `unsafe attach_raw` i `unsafe attach_shm` dołączają do już zainicjalizowanego mapowania; `attach_shm` przyjmuje `hio_trait::ShmRegion`.

`ShmSpscRing` udostępnia `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` i `cap`. `ShmMpscRing` udostępnia `try_push`, `try_pop`, `len`, `is_empty` i `cap`.

Pierścień SPSC izoluje stany producenta i konsumenta, dlatego nadaje się do użycia jednego pierścienia na każdy proces roboczy o danym PID. Pierścień MPSC zakłada wzajemne zaufanie producentów: jeśli producent ulegnie awarii po przejęciu `tail`, ale przed opublikowaniem `slot.turn`, konsument zatrzyma się na tym niedokończonym slocie.

`ShmPagedSlab<T: ShmPlain>` alokuje sloty w stałym, wstępnie zmapowanym obszarze i udostępnia `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` oraz `for_each_live`.

Gdy domknięcie w `update` wywoła panic, slot zostanie przywrócony do stanu `TAG_LIVE` sprzed aktualizacji; jego ładunek nie zostanie zmodyfikowany, a stary deskryptor pozostaje ważny. Przydzielone sloty naprawiają bity mapy bitowej błędnie wyczyszczone przez spóźnione wywołanie `free`.

Awaria po stronie zapisu w trakcie `alloc` lub `update` powoduje, że dany slot na stałe pozostaje w stanie zapisu: `free`, `update` i `try_read_snapshot` zawsze kończą się niepowodzeniem, a slot nie zostanie ponownie przydzielony. Granice awarii po stronie pierścienia opisano w dokumentacji modułu `src/shm_ring.rs`, a po stronie slabu — w tym punkcie.

Stan slotu jest oznaczany przez `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` i `TAG_RETIRED`; po osiągnięciu `SHM_GEN_MAX` slot przechodzi na stałe w stan emerytury. `ShmHandle` pakietuje numer strony, numer slotu i numer generacji, udostępniając `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` oraz `from_u64`.

`ShmError` obejmuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` i `SlabFull`. `ShmSlabHdr` to eksportowana struktura nagłówka slabu; struktury slotów nie są eksportowane na zewnątrz.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
