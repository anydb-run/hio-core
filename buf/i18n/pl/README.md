# hio_buf

Warstwa bazowa buforów runtime'u hio – zapewnia jednowątkowej pętli zdarzeń: wyrównane magazynowanie, kompaktowe widoki, nieatomowy lokalny właściciel, pulę bloków stronicowych wyrównanych do stron oraz kompozycję odczytu i zapisu bez opakowywania.

W wywołaniach odczytu i zapisu w modelu zakończenia, podczas gdy jądro trzyma bufor, w przestrzeni użytkownika nie wolno zostawiać wyłącznego wskaźnika; po powrocie bufor należy oddać w niezmienionej formie. `hio_buf` utrwala te ograniczenia w typach: adres pozostaje stabilny przez cały cykl życia, własność jest całościowo przekazywana i odbudowywana, a niepowodzenie lub anulowanie nie powodują wycieku alokacji.

## Testy wydajności

${ ./bench.md }

## Kluczowe cechy

- Przekazanie bez aliasowania: żeton trzyma pełne właścicielstwo, podczas użycia przez kernel nie ma zwisających odwołań.
- Stabilność adresu: osadzony ładunek jest podnoszony do wspólnego bloku przed przekazaniem kernelowi; przeniesienie żetonu nie unieważnia wskaźnika.
- Zwarte widoki: przesunięcia zapisywane są jako `u32`; powtarzalne podziałanie nie alokuje ponownie.
- Nieatomowe zliczanie: wewnątrz pojedynczego rdzenia liczba właścicieli jest utrzymywana zwykłą liczbą całkowitą, co eliminuje instrukcje atomowe.
- Kompaktowy modyfikowalny właściciel: `LocalBufMut` dzięki znaczkowanemu `Backing` mieści „surową alokację" i „współdzieloną głowę" w 32 bajty; odzyskiwanie czoła nie wymaga już osobnego pola adresu bazowego.
- Jednorazowa alokacja z zamrożeniem: `LocalBufMut::with_shared_cap` przydziela bezpośrednio głowę i obciążenie, po czym `freeze` jedynie przekazuje istniejącą głowę, oszczędzając drugą alokację.
- Statystyka aktywnych bloków: `BufPool::total_live_block_cnt` sumuje liczbę bloków w użyciu z pięciu klas rozmiarów.
- Puliowanie zero-copy: zamrożenie przenosi wyłącznie własność; blok jest zwracany po zwolnieniu ostatniego widoku, nagłówek jest buforowany w puli i ponownie wykorzystywany, a zamrożenie w stanie ustalonym nie alokuje pamięci.
- Kompaktowe deskrytory puli: `PooledBuf` i `ManagedBuf` mają stały rozmiar 24 bajtów; długość, poziom oraz znacznik slotu są spakowane do jednego `u32`.
- Odzyskiwanie nieaktywnych: decyzja o odmapowaniu lub o usunięciu rezydujących stron w miejscu jest podejmowana na podstawie wysokiego znacznika aktywności.
- Zgodność rozmiaru stron: `page_byte` odczytuje bazową stronę procesu, `io_align` przyjmuje większą z bazowej strony i `ALIGN_4K`, `page_round_up` / `page_round_down` służą do mapowania bloków stronicowych i zakresu odzyskiwania; 16 KiB strony Apple Silicon nie są traktowane jako 4 KiB.
- Niepowodzenie nie gubi bufora: kombinatory zwracają błąd razem z buforem.
- Domyślnie `no_std` + `alloc`: kompilacja możliwa dla celów bez systemu operacyjnego; `std` jedynie dopisuje konwersję błędów biblioteki standardowej.

## Układ plików

- `src/lib.rs`: eksport modułów; wszystkie publiczne typy importowane z korzenia crate.
- `src/error.rs`: `BufError` i konwersja do `io::Error`.
- `src/sys.rs`: prywatne wywołania systemowe i cache rozmiaru strony, podpowiedzi dużych stron, mapowanie i zwalnianie bloków stronicowych, porzucanie stron rezydentalnych.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` oraz cechy rozszerzeń podziału po stronie odczytu i zapisu: `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` oraz tokeny `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` oraz `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` i `ManagedBuf` – służą do ponownego użycia buforów odbioru zarządzanych przez backend sieciowy; `new` podczas konstrukcji rozstrzyga `buf_len` do klasy rozmiaru i cache'uje, `acquire` bezpośrednio pożycza blok z tej klasy, a przy przekroczeniu maksymalnej klasy zgłasza brak wsparcia.
- `src/comb.rs`: cztery cechy kombinatorów, a także `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: kompletny działający przykład.

## Użycie i interfejs

```rust
//! Przegląd rdzenia `hio_buf`: wyrównane magazynowanie i kompaktowe widoki, nieatomowy lokalny właściciel,
//! pula bloków stronicowych wyrównanych do stron oraz kompozytor strumieni w modelu pożyczki,
//! wszystko napędzane przez prosty jednoplikowy wykonawca na symulowanym transferze fragmentowanym.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Napędza `fut` do zakończenia w bieżącym wątku.
///
/// Każdy z poniższych symulowanych transferów kończy się bez oczekiwania na wybudzenie – wystarczy pętla pracująca na próżno.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Źródło fragmentów: pojedyncze `read` oddaje co najwyżej `frag` bajtów.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // BEZPIECZEŃSTWO: poniższe kopiowanie inicjalizuje dokładnie zakres `0..take`, a `set_len` publikuje ten sam zakres.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: od `pos` w obciążeniu dostępnych jest `take` bajtów do odczytu,
    // a bufor docelowy ma `buf_cap()` bajtów do zapisu.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: powyższe kopiowanie zainicjowało dokładnie pierwsze `take` bajty.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Cel fragmentów: pojedyncze `write` przyjmuje co najwyżej `frag` bajtów.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: po podziale każdy własny bufor odpowiada ważnemu wpisowi,
      // a `take` wciąż mieści się w tym zakresie odczytywalnym.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` jest jedynym tokenem nieprzywróconym w tym wywołaniu.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Źródło zarządzane: `fill_buf` pożycza okno o wielkości co najwyżej `frag` bajtów.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Wyrównane magazynowanie i kompaktowe widoki. `slice_mut` otwiera okno do zapisu,
  // `read_exact` je wypełnia, `into_inner` zwraca właściciela, a następnie `slice`
  // odczytuje zainicjowany prefiks – bez drugiej alokacji.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dwa własne buffory scalane w jeden wektor rozproszonych zbiorów, do użycia w pojedynczym wywołaniu.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Lokalny właściciel. Zamrożony prefiks i zamrożona stopka dzielą tę samą alokację,
  // ścieżka nie powoduje kopiowania, a blok jest odzyskiwany, gdy staje się jedynym właścicielem.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Pula bloków stronicowych. Pobieranie najmniejszego pasującego rozmiaru, wypełnianie odczytem fragmentowym i zamrażanie bez kopiowania;
  // przy destrukcji zamrożonego widoku blok jest zwracany, a nieaktywny obszar bloków stronicowych odmapowywany przy następnym przycinaniu.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Kompozytor w modelu pożyczki. `read_exact` wypełnia źródło fragmentów, `write_all` opróżnia cel fragmentów,
  // a `copy_managed_pooled` przepuszcza okno zarządzanego odczytu przez ten sam blok z puli.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Pełny, działający przykład znajduje się w [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfejs

### Pamięć wyrównana

Adres początkowy `AlignedBuf` jest wyrównany do `ALIGN_4K` (4096 bajtów); struktura zajmuje 24 bajty i służy do bezpośredniego odczytu/zapisu. Posiada wyłączną alokację całego bloku, może być przenoszona między wątkami, ale nie współdzieli bajtów zapisu.

- `try_with_cap` / `with_cap`: alokuje `cap` bajtów; widoczna długość wynosi zero; gdy układu nie da się przedstawić, pierwszy zwraca `BufError::CapOverflow`, drugi powoduje panikę.
- `with_zeroed`: alokuje `cap` bajtów i zeruje pamięć; widoczna długość jest równa pojemności.
- `from_slice`: alokuje i kopiuje `src`; widoczna długość jest równa długości kreski.
- `cap` / `len` / `is_empty`: pojemność, widoczna długość i sprawdzenie pustości.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adres pierwszego bajtu i widoczny przedrostek.
- `clear` / `truncate` / `set_len`: ukrywają wszystkie bajty, obcinają dane lub dostosowują widoczną długość; `set_len` jest `unsafe`, wywołujący musi zapewnić, że nowa długość nie przekracza pojemności.

Wartość pusta używa zwisającego wskaźnika o adresie `ALIGN_4K`; kreska zerowej długości pozostaje legalna. `Deref`, `AsRef` i `AsMut` kierują się na widoczny przedrostek. Żeton `IoBuf` to adres, pojemność i długość; `IoBufMut` dodatkowo przekazuje kernelowi całą pojemność.

### Zwarte widoki

`Slice<B>` przechowuje `start..end` nad buforem bazowym, dwa przesunięcia spakowane do `u32`; `Slice<Vec<u8>>` na celach 64-bitowych zajmuje dokładnie 32 bajty, na 32-bitowych 20 bajtów – kolejne podział nie alokuje.

- `Slice::new` / `new_mut`: sprawdzają zakres odpowiednio względem zainicjowanego przedrostka i zapisywalnej pojemności; wyjście poza zakres zwraca `BufError::SliceOutOfBound`, a gdy przesunięcie końcowe nie mieści się w `u32` zwraca `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: pobranie lub wypożyczenie właściciela; dwa ostatnie wychodzą z widoku.
- `start` / `end` / `range`: absolutne przesunięcia widoku w buforze bazowym.
- `flatten`: łączy dwa poziomy widoku w jeden; przesunięcia są liczone względem najzewnętrznego bufora.
- `IoBufExt::try_slice` / `slice`: tworzą widok dla każdego buforu tylko do odczytu; `slice` powoduje panikę przy wyjściu poza zakres.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: tworzą widok zapisywalny dla każdego bufora zapisywalnego.

`Slice` implementuje `IoBuf`, `IoBufMut` i `SetLen`: przy rozbiórce adres bazowy jest przesuwany do widocznego początku, żeton trzyma całą alokację, a przy odbudowie ten sam widok jest odtwarzany na podstawie żetonu.

### Wektor dwusegmentowy

`IoPair<A, B>` to para dwóch buforów; pola są publiczne, jedno wywołanie pozwala przesłać oba segmenty.

- `new` / `into_inner`: opakowanie i pobranie dwóch właścicieli.
- `IoVecBuf`: `vec_len` zawsze wynosi 2, `total_len` to suma dwóch zainicjowanych długości, `into_raw_vec` zapisuje co najwyżej dwa wpisy.
- `IoVecBufMut`: `total_cap` to suma dwóch pojemności, `into_raw_mut_vec` zapisuje co najwyżej dwa wpisy zapisywalne, `set_vec_len` najpierw wypełnia pierwszy segment, a dopiero potem przydziela drugi.

Po rozbiórce pierwszego bufora strażnik trzyma żeton; gdy rozbiórka drugiego powoduje panikę, strażnik odtwarza pierwszy – bez wycieku ani podwójnego zwolnienia.

### Lokalni właściciele

`LocalBuf` i `LocalBufMut` należą wyłącznie do jednego rdzenia; licznik odwołań umieszczony jest w `Cell<u32>`, typy są oznaczone jako niespełniające ani `Send`, ani `Sync`.

`LocalBuf` ma trzy sposoby przechowywania: ładunek nieprzekraczający `INLINE_CAP` (23 bajty) jest umieszczany w wartości; ładunek statyczny jest wypożyczany jako `&'static [u8]`; większy ładunek trafia do bloku współdzielonego. Blok współdzielony ma dwa rodzaje nagłówka: zwykły blok umieszcza 16-bajtowy `RcShared` i ładunek w tej samej alokacji, a odłączony nagłówek `DetachedShared` jest alokowany osobno i wskazuje surowy blok o dokładnym rozmiarze. Tylko `LocalBuf` implementuje `Clone`: ładunek inline jest kopiowany bajt po bajcie, ładunek statyczny jest współdzielony, a blok współdzielony zwiększa licznik o jeden.

`LocalBuf` implementuje `Deref<Target = [u8]>` i `AsRef<[u8]>`, a `LocalBufMut` dodatkowo implementuje `DerefMut` i `AsMut<[u8]>`.

- `INLINE_CAP`: górny limit ładunku inline, stała 23.
- `new` / `from_static`: wartość pusta nie alokuje, statyczny ładunek nie jest kopiowany.
- `copy_from_slice`: kopiuje obciążenie do wartości inline lub do zwykłego bloku wspólnego.
- `from_vec`: obciążenia nieprzekraczające `INLINE_CAP` są kopiowane inline; większe obciążenia bezpośrednio przejmują przydział stosowy `Vec`, bez kopiowania i ponownego alokowania; puste wektory są traktowane jako zwykła kopia i samodzielnie zwalniane.
- `len` / `is_empty` / `as_slice`: widoczne bajty.
- `slice`: ładunek osadzany jest kopiowany do nowej wartości osadzonej; statyczny i wspólny blok są współdzielone zero-kopiowania – wspólny blok najpierw inkrementuje, a następnie przesuwa wskaźnik.
- `split_to` / `split_off`: dzielą widoczne bajty na dwa fragmenty w podanej pozycji; wspólny blok tylko inkrementuje odwołanie i przesuwa wskaźnik, ładunek osadzany jest kopiowany w miejscu.
- `try_into_mut`: udaje się tylko wtedy, gdy obciążenie jest zwykłym blokiem wspólnym lub blokiem z oderwanym nagłówkiem i `ref_cnt == 1`; obciążenia inline, statyczne, wciąż posiadające innych właścicieli oraz bloki z puli są zwracane bez zmian. Blok z oderwanym nagłówkiem jest jednocześnie oderwany od nagłówka i przywracany do beznagłówkowego bufora do zapisu za pomocą oryginalnego adresu bazowego i pojemności. Po sukcesie, gdy `len > 0`, od `ptr` do końca bloku można zapisywać; gdy `len == 0`, prefiks jest bezpośrednio odzyskiwany.

`IoBuf::into_raw` dla `LocalBuf` najpierw podnosi niepusty ładunek osadzony do wspólnego bloku; przeniesienie żetonu nie unieważnia adresu przekazanego kernelowi; pusty osadzony zwraca zwisający adres o długości zero. Żeton `LocalRaw` w całości trzyma oryginalną wartość; `from_raw` pobiera ją bezpośrednio.

`LocalBufMut` nie ma ścieżki inline i nie implementuje `Clone`: `with_cap` przy `cap > 0` bezpośrednio alokuje surowy beznagłówkowy blok o dokładnym rozmiarze `cap` bajtów, bez jakiegokolwiek nagłówka, więc żądanie 4 KiB dokładnie trafia do klasy rozmiaru 4 KiB alokatora; `cap == 0` nie alokuje niczego, tak jak `new`. Destructór wyłączny bezpośrednio zwalnia surowy blok.

- `new` / `with_cap` / `with_shared_cap`: tworzą pustą wartość, alokują surowy blok o dokładnie `cap` bajtach albo jednocześnie alokują nagłówek współdzielony i ładunek, aby można je było bezpośrednio przekazać do późniejszego `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: widoczna długość, pojemność, sprawdzenie pustości i pozostała część zapisywalna.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: odczyt i zapis widocznych bajtów oraz zmiana długości; `set_len` jest `unsafe`.
- `clear`: ukrywa wszystkie bajty, a gdy jest jedynym właścicielem, odzyskuje zwolniony prefiks na początku bloku i zwraca go do pojemności; bloki z oderwanym nagłówkiem są jednocześnie oderwane od nagłówka i przywracane do stanu beznagłówkowego.
- `reserve`: gdy pozostała pojemność jest wystarczająca, nie alokuje; gdy jest jedynym właścicielem i cały blok wystarcza, przenosi prefiks na początek bloku i odzyskuje prefiks; w przeciwnym razie alokuje nowy surowy blok, pojemność przyjmuje maksimum z `len + additional`, `GROW_MIN` (64) i dwukrotności starej pojemności, po czym kopiuje prefiks.
- `put_slice` / `put_u8`: najpierw zapewnia miejsce, a następnie dokleja.
- `split_to_frozen` / `freeze`: zamraża pierwsze `at` bajty lub cały segment w postaci tylko do odczytu `LocalBuf`, współdzieląc ten sam blok z wartością zmienną przy nieprzekrywających się zakresach; bloki beznagłówkowe przy pierwszym współdzieleniu otrzymują oderwany nagłówek, `freeze` dla obciążeń nieprzekraczających `INLINE_CAP` przechodzi na kopiowanie inline i zwalnia surowy blok.

`LocalMutRaw` to żeton przekazywany kernelowi; `into_raw` dla `LocalBufMut` przekazuje widoczny przedrostek, `into_raw_mut` przekazuje całą pojemność.

### Rozmiar strony i wyrównanie

`ALIGN_4K` (4096) to jedynie minimalne wyrównanie dla I/O bezpośredniego – nie jest równe bazowej stronie jądra: na Apple Silicon bazowa strona wynosi 16 KiB, na niektórych arm64 Linux 64 KiB. Długość mapowania w `PageArena`, zakres odzyskiwania w `discard_range` oraz przesunięcia `F_NOCACHE`/zapisu bezpośredniego w backendach muszą być liczone od bazowej strony.

- `page_byte`: bazowa strona bieżącego procesu; na Unixie wyznaczana przez `sysconf(_SC_PAGESIZE)`; przy `feature = "std"` cache'owana jednorazowo przez `OnceLock`, w buildach `no_std + alloc` zapytywana przy każdym użyciu bez `OnceLock`; na Windows, Miri i bare-metal – fallback do `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())` – I/O bezpośredni i transfer bez cache na poziomie deskryptora używają wspólnej granulatności.
- `page_round_up` / `page_round_down`: zaokrąglają długość w górę/w dół do pełnej bazowej strony; przy przepełnieniu zaokrąglenia w górę saturuje do `usize::MAX`, a przy alokacji nadal odrzuca przez weryfikację układu.
- `PageArena`: `try_new` zaokrągla pojemność w górę do pełnej bazowej strony, `len` jest zawsze wielokrotnością bazowej strony; `discard_range` kurczy tylko do wewnątrz do pełnej bazowej strony – zakresy międzystronicowe nie uszkadzają wciąż żywych danych podstron.

### Pula bloków stron

`SizeClass` to pięć klas rozmiaru bloku, `CLASS_CNT` wynosi 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` wynosi odpowiednio 1, 2, 4, 16 i 64 KB.
- `block_per_arena`: trzy pierwsze klasy mają po 64 bloki w strefie, `K16` ma 32 bloki, `K64` ma 16 bloków.
- `arena_byte_len`: rozmiar bloku pomnożony przez liczbę bloków; zawsze wielokrotność 4 KB.
- `for_size`: najmniejsza klasa, która pomieści podany rozmiar; zero lub więcej niż 64 KB zwraca `None`.

`PoolCfg` opisuje strategię odzyskiwania; `new` domyślnie nie zatrzymuje stref; odzyskiwanie następuje dopiero po dwóch kolejnych nieaktywnych taktach.

- `with_min_keep_arena` / `min_keep_arena`: minimalna liczba stref zatrzymywanych, gdy dana klasa jest nieaktywna.
- `with_idle_tick_min` / `idle_tick_min`: liczba kolejnych nieaktywnych taktów, po której dozwolone jest odzyskiwanie.

`BufPool` w ramach jednego rdzenia utrzymuje pięć poziomów stref bloków stronicowych; każda strefa jest mapowana bezpośrednio z jądra, a stany bloków są spakowane do bitmapy `u64`: bity dostępności pierwszych 64 stref bloków stronicowych są inline w wiadrze, dalsze trafiają do uzupełniających bitmap. Alokacja i zwalnianie to zinlineowane gorące ścieżki; przy zwalnianiu tylko wtedy, gdy strefa bloków stronicowych przechodzi ze stanu pełnego na posiadanie wolnych bloków, zapisywany jest bit dostępności, w pozostałych przypadkach bitmapa pozostaje nietknięta. Stan wiadra jest przechowywany w `UnsafeCell`, każda operacja bierze wyłączone pożyczenie tylko raz w ramach tego samego wywołania i natychmiast je kończy, dzięki czemu nie występują konflikty pożyczenia ani nie ponosi się kosztu sprawdzania w czasie wykonania `RefCell`; `handle_cnt` znajduje się w pierwszym polu struktury, współdzieląc pierwszy wiersz cache z licznikiem `Rc` i gorącym polem pierwszego wiadra; ścieżka zwalniania najpierw odczytuje je, zanim zdecyduje, czy dotknąć stanu wolnych.

- `new` / `with_cfg` / `cfg`: utworzenie puli oraz odczytanie lub ustawienie strategii.
- `alloc` / `alloc_for`: wypożyczenie bloku z podanej klasy lub z minimalnej klasy pomieściwej podany rozmiar; druga opcja zwraca `None` dla zera i nadmiarowych rozmiarów.
- `trim_idle_rss`: przyjmuje monotoniczne odczyty w nanosekundach, szacuje wysoki poziom za pomocą dyskretnie ważonej średniej kroczącej o charakterze wykładniczym; odmapowuje nieczynne obszary bloków stron lub odrzuca na miejscu strony rezydentne, jednocześnie zwalniając buforowane zamrożone nagłówki; zwraca liczbę odzyskanych jednostek.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: liczba aktywnych bloków w pojedynczym poziomie lub łącznie, obszar mapowanych bloków stron i liczba mapowanych bajtów.
- Klonowanie zwiększa tylko licznik uchwytów; gdy ostatni uchwyt jest zwalniany, całkowicie nieaktywne strefy są natychmiast odmapowywane, a zajęte strefy samoczynnie się zwalniają, gdy ostatni blok zostanie zwrócony.
- `PoolInner` implementuje `ReclaimHook`, a `on_reclaim` w `BufPool` jest przekazywane do `trim_idle_rss`; kryterium `has_reclaim` jest zgodne z zapasem w stanie ustalonym `trim_idle_rss`; obszar bloków stron, który w stanie ustalonym jest zachowany, a którego strony rezydentne zostały już odrzucone, nie jest uznawany za podlegający odzyskaniu, więc pętla bezczynności może długo pozostawać uśpiona.
- `reclaim_weak`: zwraca `Weak<dyn ReclaimHook>` powiązany ze stanem współdzielonej puli. Hook żyje tak długo jak obszar bloków stronicowych – przy rejestracji hooka odzyskiwania w sterowniku nie trzeba już trzymać `Rc<BufPool>` istniejącego wyłącznie dla `Weak`.

`PooledBuf` to wypożyczony blok zapisywalny; niszczenie, zamrażanie lub zwolnienie żetonu zwracają blok do strefy.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: widoczna długość, rozmiar bloku, klasa oraz zmiana długości.
- `as_slice` / `as_mut_slice` / `set_len`: widoczne bajty oraz `unsafe` zmiana długości.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: niezainicjowany widok całego bloku oraz adres pierwszego bajtu, nieograniczony przez `len`; wywołujący zachowujący headroom/tailroom mogą bezpośrednio adresować dowolne przesunięcie nawet przy `len` równym zero, bez konieczności samodzielnego buforowania adresu bazowego. `as_uninit_mut` jest metodą `unsafe`, wywołujący musi zapewnić, że widoczny prefiks pozostaje zainicjowany.
- `open_mut`: na żądanie rozszerza widoczną długość do `offset + need` i zwraca wycinek do zapisu, pomijając ponowne zerowanie bloków w pełni zainicjalizowanych; wypełnienie zerami niezapisanego ogona jest wykonywane na żądanie wyłącznie wtedy, gdy wcześniej przez nieiniciowany widok naruszono semantykę całego bloku.
- `freeze`: zamraża widoczne bajty jako `LocalBuf`, zastępując nagłówek nagłówkiem bloku z niestandardową funkcją zwalniania; nagłówek jest pobierany z bufora puli i zwracany do bufora podczas destrukcji ostatniego widoku; zamrożenie i zwolnienie w stanie ustalonym nie alokują pamięci. Nawet po zwolnieniu wszystkich deskryptorów puli blok zostanie zwrócony do właściwego obszaru bloków stron; wartości null są zwracane bezpośrednio.
- Implementuje `IoBuf`, `IoBufMut` i `SetLen`; żeton `PooledRaw` trzyma cały blok.

### Kombinatory

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` są automatycznie implementowane dla wszystkich odpowiadających strumieni; zwracają natywny `impl Future` bez opakowywania.

- `read_exact`: wypełnia zakres `0..buf_cap()`; w pierwszej próbie bufor jest bezpośrednio przekazywany do strumienia, bez owijania w `Slice`, po wypełnieniu zwraca; tylko częściowe odczyty lub `Interrupted` wchodzą w pętlę kontynuacji; pojemność zero zwraca sukces bezpośrednio, przekroczenie `u32::MAX` jest odrzucane przed przekazaniem; gdy źródło kończy się wcześniej, zgłaszane jest `UnexpectedEof`, gdy strumień zmniejszy bufor, zgłaszane jest `InvalidData`.
- `write_all`: zapisuje cały zainicjalizowany prefiks; w pierwszej próbie bufor również jest bezpośrednio przekazywany, po zapisaniu w jednej próbie zwraca; gdy odbiorca nie przyjmuje żadnego bajtu, zgłaszane jest `WriteZero`.
- `write_vec_all`: zapisuje cały wektor zgodnie z `total_len`; po częściowym zapisie wewnętrzny kursor ukrywa zaakceptowane bajty, następna runda kontynuuje z poprawnej pozycji; zwraca `(wynik, liczba zaakceptowanych bajtów, oryginalny wektor)` – przy niepowodzeniu również zwraca zapisany prefiks, by wywołujący mógł zdecydować, czy można odtworzyć całość.
- `write_pair_all`: za pomocą `IoPair` jednorazowo przesyła dwa bufory; jeśli warstwa transportowa nie przyjęła żadnych bajtów i odrzuciła zapis rozproszony/zbiorczy z `Unsupported`, automatycznie przełącza się na dwa kolejne wywołania `write_all` i zwraca oba bufory w niezmienionej postaci.
- `read_exact_at`: odczyt lokalizowany przez `&self` począwszy od `off`; przesunięcie przesuwa się wraz z postępem; gdy suma przesunięć przekroczy `u64`, zgłasza `BufError::OffsetOverflow`.
- `write_all_at`: dokonuje pozycyjnego zapisu całego zainicjalizowanego prefiksu przy użyciu `&self`, co pozwala na równoczesny zapis do rozłącznych fragmentów tego samego uchwytu.

W przypadku błędu każda metoda zwraca bufor razem z błędem.

### Kopia zarządzana

`copy_managed` i `copy_managed_pooled` zapisują w strumieniu wyjściowym okna wypożyczane przez zarządzany odczytywacz; okno jest najpierw kopiowane do bufora tymczasowego, następnie wycofywane przez `consume`, i dopiero wtedy przekazywane do zapisu – dzięki temu zapis nie wypożycza bufora pierścieniowego odczytywacza.

- Obie współdzielą tę samą pętlę: ponowne pobieranie bufora tymczasowego tylko gdy jego pojemność nie wystarcza na bieżące okno, w przeciwnym razie ponowne użycie; okno jest najpierw surowo kopiowane do bufora tymczasowego i `set_len`, potem `consume` wycofuje.
- `copy_managed`: w pierwszej rundzie przydziela stacyjny 64 KBowy `LocalBufMut` bez głowy jako bufor tymczasowy.
- `copy_managed_pooled`: pierwsza runda pobiera z puli najmniejszy blok pomieściwj rozmiar okna; gdy okno rośnie, maksymalnie do `K64`; przekroczenie wszystkich klas zgłasza `InvalidInput`; blok tymczasowy pochodzi z puli – przy niepowodzeniu lub odwołaniu jest zwracany bezpośrednio.
- Obie funkcje zwracają całkowitą liczbę bajtów przyjętych przez strumień wyjściowy; przekroczenie `u64` w liczeniu zgłasza `InvalidData`.

Jedyna różnica między nimi to źródło bufora tymczasowego: pierwszy tworzy własny blok stogu, drugi ponownie wykorzystuje blok z puli.

### Cechy i bramkowanie kompilacji

Domyślnie włączony `std`; po wyłączeniu kompilacja jako `#![no_std]` + `alloc`, dostępna na celach bez systemu operacyjnego takich jak `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: zachowuje zachowanie hosta bez zmian.
- `std`: dodaje jedynie konwersję do `std::io::Error` oraz transparentnie przekazuje `hio_trait/std` i `thiserror/std`.
- Zależność `libc` na Unixie ma wyłączone domyślne cechy, dzięki czemu build `#![no_std]` z `--no-default-features` jest możliwy.

Bez `std` `BufError` nadal konwertuje do `hio_trait::IoError`; jedynie konwersja do `std::io::Error` jest bramkowana. Na celach bare-metal alokacja bloków stronicowych idzie przez `alloc_zeroed` globalnego alokatora, zwalnianie przez `dealloc`, a `discard_chunk` zwraca `false`.

### Błędy

`BufError` ma trzy warianty: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`. Przy włączonym `std` konwersja do `io::Error` jednolicie mapuje na `InvalidInput`; w dowolnej kombinacji cech można konwertować do `hio_trait::IoError`.

## Szczegóły testów wydajności

${ ./bench/detail.md }
