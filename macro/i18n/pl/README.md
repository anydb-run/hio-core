# hio_macro

Crate makro procesowo-edytującego hio, który przekształca `async fn` w gotowy do uruchomienia punkt wejścia lub test.

Makro w czasie kompilacji parsuje atrybuty i sygnaturę funkcji, rozwijając je do synchronicznej funkcji opakowania: wewnętrznie zachowuje oryginalną asynchroniczną treść funkcji, zewnętrznie buduje i steruje środowiskiem uruchomieniowym zgodnie z liczbą rdzeni i trybem wykonywania. W przypadku nieprawidłowych atrybutów lub sygnatury makro generuje `compile_error!` w położeniu błędnego tokenu.

## Kluczowe cechy

- Brak zewnętrznych bibliotek makro: analiza leksykalna i rekurencyjny parser opuszczający korzystają wyłącznie z biblioteki standardowej `proc_macro`, bez zależności od bibliotek takich jak `syn` czy `quote`.
- Parser można testować niezależnie: `src/parse/` abstrahuje zakresy i surowe tokeny za pomocą typów generycznych; testy znajdują się w `tests/parse.rs` i działają bez serwera `proc_macro`.
- Analiza atrybutów w czasie kompilacji: `core_cnt`, `mode`, `mock`, `crate` są weryfikowane po kolei; zduplikowane, nieznane lub niepoprawne wartości atrybutów powodują błąd na odpowiednim tokenie.
- Pojedynczy rdzeń i symetryczna wielordzeniowość: `master` steruje future na jednym rdzeniu koordynującym i zwraca wynik bez zmian; `each` uruchamia po jednym future na każdym rdzeniu, zbierając wyniki ze wszystkich rdzeni.
- Testy z symulowanym sterowaniem: `mock = true` zastępuje rzeczywiste sterowanie deterministycznym `hio_mock::MockDriver`, pozwalając na uruchamianie testów bez angażowania planisty systemu operacyjnego.

## Układ plików

- `src/lib.rs`: dwa punkty wejścia makro atrybutowych – `main` i `test` – oraz logika zachowywania tokenów, emisji fragmentów kodu i rozwijania.
- `src/parse/`: czysto Rustowy rekurencyjny parser opuszczający. `mod.rs` definiuje model tokenów i współdzielone pomocniki, `attr.rs` parsuje parametry atrybutów, `item.rs` parsuje `async fn`; na zewnątrz udostępnia konfigurację atrybutów `AttrCfg`, opis funkcji `FnSpec` oraz błąd z zakresem `ParseErr`.

## Użycie i interfejs

`#[hio::main]` i `#[hio::test]` są ponownie eksportowane przez crate fasadowy [hio](https://docs.rs/hio) w domyślnie włączonym module `macro`; można też bezpośrednio pisać `hio_macro::main` oraz `hio_macro::test`.

Oba mogą dekorować wyłącznie `async fn`, przyjmują co najwyżej jeden parametr kontekstowy, a nie akceptują parametrów generycznych, klauzul `where`, odbiorców `self` ani modyfikatorów `const`, `unsafe`, `extern`.

`#[hio::test]` automatycznie dodaje `#[test]`, jeśli go brakuje, zachowując istniejące atrybuty i widoczność wywołującego, dzięki czemu `#[should_panic]` nadal działa.

### Parametry atrybutów

- `core_cnt = N`: dodatnia liczba całkowita określająca liczbę rdzeni; obsługiwane są prefiksy dziesiętne, `0x`, `0o`, `0b` oraz separacja za pomocą podkreślników; używane wyłącznie w `mode = "each"`, wpisanie `N` w trybie `master` wywołuje błąd.
- `core_cnt = "all"`: wykorzystanie wszystkich rdzeni logicznych dozwolonych przez topologię platformy. Używane wyłącznie w `mode = "each"`, w trybie `master` wywołuje błąd.
- `core_cnt = "p_core"`: preferuje rdzenie wydajnościowe; w ich braku sprowadza się do wszystkich dozwolonych rdzeni. `master` używa go wyłącznie do wybrania rdzenia przywiązanego – liczba rdzeni zawsze wynosi 1.
- `mode = "master"`: domyślny tryb. Jeden rdzeń koordynujący steruje jednym future i zwraca jego wartość bez zmian.
- `mode = "each"`: każdy rdzeń uruchamia po jednym future, zwracając wartość rdzenia 0. Jeśli typem zwracanym jest literalny `Result<...>`, to `Err` z dowolnego rdzenia powoduje zwrócenie tego błędu globalnie; aliasy typów nie są rozpoznawane.
- `mock = true` lub nagie `mock`: wyłącznie dla `#[hio::test]`; zastępuje sterowanie deterministycznym `hio_mock::MockDriver`, a crate testowy musi bezpośrednio zależeć od [hio_mock](https://docs.rs/hio_mock). Nie można łączyć z `mode = "each"` ani `core_cnt`.
- `mock = false`: jawnie wyłącza symulowane sterowanie, używając środowiska uruchomieniowego platformy.
- `crate = <identyfikator>`: gdy crate fasadowy `hio` jest importowany pod aliasem, podaje faktyczny identyfikator.

### Punkt wejścia jednorodzeniowego

```rust
use std::io;

// Domyślny tryb master: jeden rdzeń koordynujący steruje future, wartość zwracana jest bez zmian
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Symetryczna wielordzeniowość

```rust
use std::io;

use hio::CoreCtx;

// 4 rdzenie uruchamiają po jednym future; zwracana jest wartość rdzenia 0, błąd z dowolnego rdzenia powoduje błąd globalny
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Testy z symulowanym sterowaniem

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Uruchomienie na deterministycznym sterowniku; argumentem jest Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Test na każdy rdzeń

```rust
use hio::CoreCtx;

// Każdy rdzeń uruchamia po jednym future; CoreCtx udostępnia core_idx, cpu oraz driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
