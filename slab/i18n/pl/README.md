# hio_slab

Podstawowa warstwa niskopoziomowa hio działająca w warunkach ograniczonej pamięci, zapewniająca jednordzeniowej pętli zdarzeń inwazyjny łańcuch oczekiwania, zarządzane stronami sloty w toku, współdzielone na poziomie backendu krawędziowego klucze gotowości oraz tabelę slotów subskrypcji sygnałów.

Wywołania systemowe typu completion trzymają bufor i strukturę platformową do momentu powrotu, a zadanie może zostać wcześniej anulowane; harmonogramer musi także opróżniać budziki w kolejności FIFO i pozostawiać po stronie użytkownika zdarzenia krawędziowe zgłoszone przez jądro tylko raz. Wszystkie te struktury należą wyłącznie do jednego rdzenia i nie są współdzielone między wątkami.

## Ocena wydajności

${ ./bench.md }

## Kluczowe cechy

- Inwazyjny łańcuch oczekujących: `LinkNode` zajmuje 16 bajtów, lokalizowany przez wskaźniki poprzedniego/następnego i stałe przesunięcie; lista nie posiada elementów, `DrainGuard` wykorzystuje sentinel do bezpiecznego co do ponownego wejścia opróżniania FIFO — wywołania zwrotne mogą nadal dodawać elementy za sentinel.
- Zasoby in-flight: `InFlightSlot` ma dokładnie 64 bajty, `SlotCtx` znajduje się na przesunięciu 0, a struktura nadpisująca platformy może przekazać adres zasobu bezpośrednio do jądra.
- Pola osieroce: przy anulowaniu pola o rozmiarze ≤ 24 bajtów i wyrównaniu ≤ 8 bajtów są przechowywane inline, pozostałe są skrzynkowane; oba są uwalniane dopiero po nadejściu zakończenia, destruktor pozostaje na rdzeniu właściciela.
- Tablica stron: każda strona ma 4 KB i mieści 64 sloty; `hio_trait::BitDir` włącza pierwsze słowo mapy bitowej, a jedno wywołanie `trailing_zeros` służy do odnalezienia pustej strony lub pustego slotu.
- Adaptacyjne odzyskiwanie: `PagedSlab::reclaim_idle` szacuje liczbę aktywnych slotów za pomocą `hio_trait::EwmaWatermark` i zwalnia wyłącznie strony o w pełni wypełnionej masce.
- Ochrona przed ABA: podczas odzyskiwania stron `gen_floor` jest przesuwany zgodnie z zasadą zawijania; nowe strony rozpoczynają się od zaktualizowanego identyfikatora generacji, dzięki czemu spóźnione zakończenia nie trafią do ponownie wykorzystanych slotów.
- Generacyjna gęsta tabela slotów: `GenSlab<T>` przechowuje wartości gęsto za pomocą `entry_li`, a wolne indeksy są wpięte jako lista w sam pusty slot; przy ładunku `u64` każdy slot zajmuje tylko 16 bajtów; rozwiązywanie po kluczu w czasie O(1). `iter` / `iter_mut` iterują wraz z kluczami; po osiągnięciu szczytu identyfikatorów następuje zawinięcie do 1, dzięki czemu sloty można zawsze ponownie wykorzystać, a `reset` / `drain` zachowują niezależną następną generację dla każdego indeksu, przez co przy odbudowie stare klucze tracą ważność.
- Płaska tabela slotów: `Slab<T>` adresuje za pomocą indeksów `u32`, wartości są przechowywane w sposób ciągły, a wolne indeksy są wpięte w sam pusty slot; wstawianie ponownie wykorzystuje najbliższą lukę. Uchwyty nie zawierają identyfikatorów i są przekazywane właścicielom chronionym przez istniejące liczenie referencji; w stanie stabilnym nie dochodzi do alokacji.
- Tabela słabych haków: `WeakHookList<T>` awansuje słabe haki do bufora ponownie wykorzystywanych silnych uchwytów, przy czym w stanie stabilnym cykle nie wykonują alokacji; `take_live` / `give_back` pozwalają wykonywać wywołania zwrotne poza pożyczeniem, a `has_reclaim` pozwala pętli wolnych slotów ocenić, czy nadal trzeba wybudzać.
- Strażnik przywracania bufora: `RawGuard` oraz poszczególne strażniki typowane znajdują się w `hio_trait` i odtwarzają token przy destrukcji lub jawnym przywróceniu; sama tabela slotów nie zależy od implementacji kontraktu buforowania.
- Kolejka odroczonej pracy: `DeferQueue<O, T>` przechowuje za pomocą `RefCell` zadania oczekujące na wykonanie na bieżącym rdzeniu; jeśli uchwyt zostanie zniszczony, gdy pętla jest pożyczona, praca zwalniająca jest odkładana do następnej rundy; opróżnianie najpierw pobiera całą kolejkę, a wywołania zwrotne mogą ponownie wstawiać do kolejki.
- Klucz gotowości: `ReadyKey` pakuje indeks slotu i identyfikator w jedno 64-bitowe słowo; `encode` / `decode` to ABI współdzielone przez `udata` epoll, `udata` kqueue i klucze zakończenia; `GEN_MAX` i `READY_PER_SEG` ustalają limit identyfikatorów oraz liczbę slotów na segment.
- Tabela slotów sygnałów: `SignalTable` ponownie wykorzystuje sloty za pomocą 8-bajtowego `ReadyKey`, utrzymuje liczniki arm na bieżącym rdzeniu według rodzaju sygnału oraz buforuje sygnały oczekujące na dostarczenie, błędy i budziki; zwolnienie wymaga tylko jednego wyszukiwania.
- Przenośna podstawa: kompilacja z `#![no_std]` + `alloc` nie wprowadza żadnych blokad, operacji atomowych ani typów współdzielonych między rdzeniami poza `hio_trait`; tylko Unix i Windows korzystają z alokacji platformowej i zatwierdzania pamięci wirtualnej, a cel bez systemu operacyjnego przechodzi na alokator globalny.
- Stronicowana generacyjna tabela slotów obiektów: `PagedGenSlab<T>` przechowuje dowolne wartości `T` za pomocą `[MaybeUninit<T>; 64]`, 64-bitowej bitmapy zajętości `occ` oraz hierarchicznej bitmapy `hole` (`BitDir`), eliminując narzut dyskryminatora `Option<T>`; `reclaim_idle` współdzieli z `PagedSlab` poziom EWMA, dzięki czemu po nagłym obciążeniu strony są zachowywane, zamiast być natychmiast wielokrotnie włączane i wyłączane.
- Układ w czasie kompilacji: kluczowe struktury mają rozmiar w bajtach i wyrównanie ustalone przez `assert_size!` oraz `assert_align!`.

## Bramki cech

- `std` (domyślnie): jedynie przekazuje `hio_trait/std`, a zachowanie kompilacji hosta pozostaje niezmienione.
- Po wyłączeniu domyślnej cechy crate kompiluje się z `#![no_std]` + `alloc` i można go ponownie wykorzystać na `target_os = "none"`; zatwierdzanie pamięci wirtualnej platformy degraduje się do alokatora globalnego.

## Układ plików

- `src/lib.rs`: eksport modułów; wszystkie publiczne typy są importowane z korzenia crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` oraz `DrainGuard`.
- `src/slot.rs`: 64-bajtowy `InFlightSlot`, klucze pokoleniowe oraz kontekst pola osierocego.
- `src/paged.rs`: strony 4 KB, dwupoziomowe tablice bitowe i odzyskiwanie na poziomie stron.
- `src/paged_gen.rs`: 64-slotowa stronicowana generacyjna tabela slotów `PagedGenSlab<T>` z `[MaybeUninit<T>; 64]` oraz `SlabKey`.
- `src/gen_slab.rs`: generacyjna gęsta tabela slotów `GenSlab<T>`.
- `src/slab.rs`: płaska tabela slotów `Slab<T>` adresowana indeksami `u32`.
- `src/defer.rs`: kolejka odroczonej pracy bieżącego rdzenia `DeferQueue` oraz określanie właściciela `DeferOwner`.
- `src/weak_hook.rs`: tabela słabych haków `WeakHookList` oraz próg wolnej pojemności `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` oraz `READY_PER_SEG`.
- `src/signal.rs`: tabela slotów subskrypcji sygnałów `SignalTable` oraz wynik odpytywania `SignalPoll`.
- `src/waker.rs`: budzik w pojedynczym slocie `WakerSlot`, wykorzystujący w pełni bezpieczny `Cell<Option<Waker>>`, aby węzły oczekujące na stosie mogły wymieniać i odzyskiwać budzik poza pożyczeniem.
- `src/weak_hook.rs`: rejestr słabych haków `WeakHookList<T>`, obsługujący usuwanie, opróżnianie oraz odzyskiwanie wolnej pojemności.
- `examples/slab_basic.rs`: kompletny, działający przykład.

## Użycie i interfejs

```rust
//! Ćwiczenie podstawowych komponentów `hio_slab`: inwazyjnych łańcuchów oczekiwania oraz stronicowanych slotów w toku.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// Górny limit osadzonych sierot o ładunku przekraczającym 24 bajty, oznaczonych jako `!Send` za pomocą `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// Oczekujący z węzłem łączącym osadzonym pod stałym przesunięciem.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: przez cały okres życia `Waiter` `node` zachowuje to przesunięcie bajtowe,
// a każdy połączony oczekujący jest umieszczony w stałym `Box` i się nie przemieszcza.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Łańcuch inwazyjny: stały oczekujący jest dołączany od końca, a strażnik opróżnia go w kolejności FIFO,
  // przy destrukcji odczepiając wartownika od łańcucha.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: oczekujący w pudełku pozostaje nieruchomy przez cały czas opróżniania,
    // i jest połączony z tym łańcuchem tylko raz.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: wartownik pozostaje nieruchomy przez cały czas życia strażnika, początkowo niepołączony,
  // a przy destrukcji strażnika łańcuch nie jest pożyczony.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: wyjęty oczekujący jest nadal trzymany przez `waiter_li`, którego okres życia jest dłuższy niż pętli,
    // co zapewnia jego nieruchomość.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Slot w toku: samodzielny slot demonstruje `arm`; stronicowana tabela slotów wydaje klucze z ochroną generacyjną,
  // i odzyskuje całkowicie puste strony.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // Porzucony future przekazuje ładunek większy niż bufor wewnętrzny. Slot opakowuje go,
  // zwalniając go dopiero po dotarciu sygnalizacji zakończenia w jądrze.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

Pełny przykład znajduje się w [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interfejs

### Inwazyjna lista łączy

`LinkTarget` wskazuje przesunięcie bajtowe `NODE_OFFSET` osadzonego `LinkNode`; po umieszczeniu wartości w liście musi ona zachować stały adres — w przykładzie realizuje się to przez `Box` z przypięciem.

`IntrusiveList<T>` nie posiada elementów; jedynie modyfikuje wskaźniki węzłów.

- `new` / `is_empty`: utworzenie pustej listy i sprawdzenie, czy jest pusta.
- `push_back` / `push_front`: wstawienie na końcu lub na początku; wywołujący gwarantuje, że cel jest przypięty i nie znajduje się w innej liście.
- `peek_front`: odczytuje cel na początku listy, nie usuwając go z niej.
- `pop_front` / `pop_back`: odłączenie i zwrócenie celu.
- `remove`: odłączenie zadanego celu w czasie stałym; zwraca `false`, jeśli cel nie jest w liście.
- `detach_all`: przejście całej listy w czasie stałym; pierwotna lista zostaje pusta.

`DrainGuard::new` zawiesza sentinel na końcu listy; `pop_next` zwraca elementy przed sentinelem po kolei; przy destrukcji guard usuwa sentinel. W trakcie opróżniania wywołania zwrotne mogą wyłącznie `push_back` lub `remove`; nowe elementy lądują za sentinelem i nie przedłużają bieżącej rundy.

### Zasoby in-flight

`SlotState` to `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` oraz `OrphanNotif`.

`InFlightSlot` ma stałe 64 bajty; stan i znacznik osierocenia są upakowane w tym samym bajcie.

- `new`: utworzenie wolnego slotu o zadanym pokoleniu.
- `arm`: slot przechodzi ze stanu wolnego do `Submitted`, zapisując typ operacji i znacznik pomocniczy.
- `register_waker` / `complete` / `complete_notif`: rejestracja wakera i zastosowanie zakończenia; operacje dwufazowe najpierw wchodzą w `PendingNotif`, a wezwanie następuje po zakończeniu drugiej fazy.
- `take_result`: pobranie kodu wyniku i znacznika zakończenia po ukończeniu.
- `abandon`: przekazuje ładunek w momencie porzucenia zadania; ładunki o rozmiarze nieprzekraczającym 24 bajtów i wyrównaniu nie większym niż 8 bajtów są przechowywane wewnętrznie, pozostałe są opakowywane i dekonstruowane dopiero po dotarciu sygnalizacji zakończenia. Zwraca `(można natychmiast zwolnić, wstrzymany budzik)`, a budzik jest zwracany wywołującemu do dekonstrukcji poza pożyczonym zakresem.
- `abandon_keep_ctx`: gdy jądro nadal przechowuje strukturę kontekstu, zmienia jedynie jej stan, nie zapisując ładunku; również zwraca `(można natychmiast zwolnić, wstrzymany budzik)`.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: odczyt stanu, znaczników i pokolenia.
- `ctx_raw_ptr` / `raw_ctx_ptr`: uzyskują surowy adres kontekstu; `gen_raw` odczytuje numer generacji bez tworzenia referencji.

`SlotCtx` to 32-bajtowy union, którego przesunięcie 0 pokrywa się z adresem slotu. Zapisywanie ładunku, dekonstrukcja oraz widok nakładania na poziomie platformy są realizowane wewnętrznie przez `InFlightSlot`.

- `is_inline`: sprawdza, czy ładunek można przechowywać wewnętrznie.

`SlotKey` składa się z `idx` i `r#gen`; `encode` / `decode` konwertują między 64-bitowym słowem a kluczem. `CompleteAction` to `None`, `Wake` lub `ReleaseSlot`.

### Stronicowana tablica

`PagedSlab` zarządza 64 slotami in-flight w stronicach 4 KB; `SLOT_PER_PAGE` to liczba slotów na stronę; `Page` jest typem układu strony, asertycznie w czasie kompilacji 4096 bajtów z wyrównaniem 4096.

- `new` / `with_min_keep_page`: utworzenie tablicy i ustawienie minimalnej liczby stron do zachowania.
- `alloc` / `free` / `free_take_waker`: alokuje slot z załadowanym ładunkiem i zwraca klucz lub zwalnia slot na podstawie klucza; w ścieżce anulowania `free_take_waker` pobiera wstrzymany budzik do dekonstrukcji poza pożyczonym zakresem. Po zwolnieniu licznik generacji jest inkrementowany z nawinięciem, a slot zawsze wraca do mapy bitowej wolnych miejsc.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: uzyskanie surowego wskaźnika, widoku współdzielonego lub wyłącznego po kluczu; przeterminowany klucz zwraca `None`.
- `reclaim_idle`: przyjmuje monotonny zegar nanosekundowy, uwalnia w pełni puste strony zgodnie z celem EWMA i zwraca liczbę stron.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: liczba aktywnych slotów, liczba aktywnych stron oraz początkowy numer generacji nowej strony.

### Tabela slotów obiektów wielopokoleniowych z podziałem na strony

`PagedGenSlab<T>` zarządza dowolnym typem obiektu `T` za pomocą tablicy `[MaybeUninit<T>; 64]` wraz z mapą bitową `occ`, zabezpieczeniem dekonstrukcji `Page::drop` oraz hierarchiczną mapą bitową `hole` (`BitDir`); automatycznie zwalnia całkowicie puste strony podczas odzyskiwania na poziomie strony.

- `new`: tworzy pustą tabelę.
- `insert` / `try_insert_with`: alokuje slot i generuje klucz ochrony wielopokoleniowej `SlabKey`; ta druga funkcja umożliwia powiązanie zewnętrznych zasobów z predefiniowanym kluczem podczas konstruowania oraz wycofanie operacji bez wycieków w przypadku niepowodzenia.
- `remove` / `get` / `get_mut`: weryfikuje generację na podstawie klucza, a następnie usuwa lub pożycza wartość; klucz starszej generacji zwraca `None`.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: zwalnia całkowicie puste strony, których liczba przekracza wygładzone zapotrzebowanie, zgodnie z progami EWMA, i zgodnie z zasadą nawinięcia inkrementuje `gen_floor`, aby zapobiec problemowi ABA; druga funkcja dodatkowo informuje wywołującego o indeksach zwróconych stron.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: iteruje po żywych wartościach oraz zwraca rozmiar, pojemność i liczbę stron.

### Gęsta tabela slotów wielopokoleniowych

`GenSlab<T>` przechowuje wartości gęsto według indeksów, a wolne indeksy tworzą listę powiązaną składającą się z pustych slotów; wyszukiwanie wykonuje tylko jedno sprawdzenie górnej granicy numeru generacji oraz jedno porównanie stanu.

- `new` / `with_gen` / `with_gen_max`: tworzy tabelę, opcjonalnie ustawiając dolną granicę generacji dla nowych slotów lub górną granicę nawinięcia; jeśli dolna lub górna granica nie mieści się w zakresie `1..=GEN_MAX` lub dolna granica jest wyższa od górnej, następuje panic w miejscu wywołania; w przypadku wywołań z konstantami błąd jest zgłaszany w czasie kompilacji.
- `insert` / `remove`: wstawia wartość i zwraca klucz lub pobiera wartość na podstawie klucza; jeśli numer generacji klucza się nie zgadza, `remove` zwraca `None`.
- `get` / `get_mut` / `contains`: na podstawie klucza odnajduje żywą wartość; przeterminowane klucze oraz indeksy spoza tabeli zwracają `None`.
- `iter` / `iter_mut`: iteruje po żywych wartościach wraz z kluczami.
- `len` / `is_empty` / `slot_cnt`: zwraca liczbę żywych wartości, informację o pustce oraz liczbę przydzielonych slotów.
- `reset` / `drain`: czyści i zwalnia tablicę slotów, jednocześnie zapisując dla każdego indeksu osobną następną generację (używaną przy ponownym utworzeniu indeksu; elementy na końcu, które nie zostały ponownie utworzone, są zachowywane aż do momentu utworzenia danego indeksu); klucze, które były nadal ważne przed resetowaniem, stają się nieprawidłowe przy pierwszym ponownym utworzeniu odpowiadającego im indeksu.

Po osiągnięciu `GEN_MAX` numer generacji nawija się z powrotem do 1, a sloty można stale ponownie wykorzystywać,

### Płaska tabela slotów

`Slab<T>` przechowuje wartości gęsto pod indeksami `u32`, a wolne indeksy są łączone w łańcuch przez puste sloty; identyfikatory nie zawierają kodów, a bezpieczeństwo ponownego wykorzystania zapewnia własny licznik referencji właściciela.

- `new`: tworzy pustą tabelę.
- `insert` / `remove`: wiąże wartość i zwraca indeks lub pobiera wartość; nieprawidłowy indeks zwraca `None`.
- `get` / `get_mut`: na podstawie indeksu zwraca aktywną wartość.
- `clear`: zwalnia wszystkie wartości i zwraca sloty do tabeli wolnych miejsc.
- `len` / `is_empty` / `slot_cnt`: liczba aktywnych wartości, sprawdzenie pustki oraz liczba przydzielonych slotów.

### Kolejka zadań odroczonych

`DeferOwner` określa właściciela, do którego należy element kolejki: `Weak<T>` traci ważność po zerowaniu licznika silnych referencji, `Rc<T>` jest zawsze aktywny, a `()` oznacza brak rozróżnienia właściciela; `is_alive` / `same_owner` służą do wycinania i opróżniania.

`DeferQueue<O, T>` przechowuje pary `(właściciel, element)` i za pomocą `Cell<bool>` odzwierciedla stan niepustki, dzięki czemu sprawdzenie pustki nie wymaga pożyczania kolejki.

- `new`: tworzy pustą kolejkę bez alokacji.
- `push`: dodaje element dla podanego właściciela.
- `is_empty` / `len`: sprawdza, czy kolejka jest pusta, oraz zwraca rzeczywistą liczbę elementów.
- `retain_other`: odrzuca elementy podanego właściciela, zachowując elementy z innych pętli na tym samym wątku; służy do zamykania pętli.
- `drain_with`: pobiera całą kolejkę i dla każdego elementu należącego do aktywnych właścicieli wywołuje funkcję zwrotną; wewnątrz funkcji zwrotnej można ponownie wywołać `push`, a nowe elementy pozostaną do następnej rundy.
- `take_all`: pobiera wszystkie elementy (w tym te, których właściciele stracili ważność).

### Tabela słabych haków

`WeakHookList<T: ?Sized>` rejestruje haki za pomocą `Weak`, obsługuje `Weak<dyn Trait>` i nie przedłuża czasu życia właściciela; bufor silnych identyfikatorów jest ponownie wykorzystywany między rundami i zwalniany tylko wtedy, gdy lista jest pusta, a jej pojemność przekracza `IDLE_CAP` (8).

- `new`: tworzy pustą tabelę bez alokacji.
- `register` / `register_rc`: rejestrują odpowiednio na podstawie `Weak<T>` lub `&Rc<T>`.
- `is_empty` / `len`: zwracają liczbę zarejestrowanych, wliczając elementy, które straciły ważność.
- `take_live` / `give_back`: przenosi żywe haki do tymczasowego bufora i zwraca je po zakończeniu pożyczania; funkcja zwrotna może bezpiecznie ponownie wejść do pętli między tymi dwoma krokami.
- `drain_with`: wewnętrznie wykonuje przeniesienie, realizację i zwrot; w trakcie działania funkcji zwrotnej nie wolno ponownie wchodzić do pętli.
- `has_reclaim` (wymaga `T: ReclaimHook`): czy którykolwiek z żywych haków nadal posiada pamięć do odzyskania, co pozwala pętli bezczynności podjąć decyzję o kontynuowaniu planowania odzyskiwania.
- `has_idle_capacity` / `reclaim_idle`: zgłasza i uwalnia nadmiarowy bufor zgodnie z `IDLE_CAP`; `has_idle_capacity_with` oraz `reclaim_idle_with` przyjmują niestandardowy próg.
- `clear`: odrzuca wszystkie haki i bufory.

### Klucze gotowości

`ReadyKey` składa się z `idx` oraz `r#gen`; `encode` / `decode` konwertują między 64-bitowym słowem a kluczem i stanowią ABI współdzielone przez `udata` w epoll, `udata` w kqueue oraz klucze zakończenia.

- `new`: pakuje indeks gniazda oraz identyfikator.
- `encode` / `decode`: konwertują między `u64` a kluczem; identyfikator umieszczony jest w wyższych 32 bitach.
- `GEN_MAX`: górna granica identyfikatora (2³¹ − 1); po osiągnięciu następuje przepełnienie do 1 i kontynuacja dostarczania, gniazda nie są wycofywane.
- `READY_PER_SEG`: 64 gniazda gotowości na segment, do samodzielnego przydzielania tablic gniazd przez warstwę dolną.

`SignalTable` przechowuje gniazda subskrypcji sygnałów; `open` / `release` / `poll_next` / `clear_waker` jednolicie używają 8-bajtowego `ReadyKey`; `release` za jednym wyszukiwaniem wykonuje weryfikację i zwolnienie, a `poll_next` najpierw dostarcza sygnały z pamięci podręcznej, następnie błędy, a na końcu rejestruje budzik i zwraca `Pending`.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
