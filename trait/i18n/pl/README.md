[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Czysto kontraktowa warstwa czasu wykonania hio, obejmująca przekazanie buforów, operacje scatter/gather, przetwarzanie partii danych, topologię sprzętową, przebudzenie międzyrdzeniowe oraz interfejsy platformy, protokołu i sterownika plików.

Komplekcyjne wywołania systemowe wymagają trzymania bufora przez cały czas trwania, dlatego `IoBuf` rozłącza bufor na token właściciela oraz adres i długość wymagane przez jądro, a po zakończeniu wywołania odtawia go za pomocą tokenu.

Token o identycznym układzie bezpośrednio nadpisuje oryginalny bufor w stercie; rozłączanie i przywracanie nie generuje dodatkowych alokacji. Gdy układ tokenu różni się, stosuje się niezależną tablicę tokenów, a podczas rozwijania odtawia już rozdzielone elementy.

## Główne cechy

- Zero zależności zewnętrznych: wyłącznie biblioteka standardowa, błędy i diagnostyka pisane ręcznie, do transparentnego przekazywania do warstw wyższych.
- Zero dodatkowych alokacji dla pojedynczego bufora: rozłączanie `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` i niestandardowych ram o stałej długości przenosi wyłącznie własność.
- Modyfikacja kontenera in place: `Vec<B>` i `Box<[B]>` bezpośrednio nadpisują oryginalny bufor w stercie, gdy układ tokenu i elementu jest identyczny; tablicę tokenów alokuje się osobno dopiero w przypadku różniących się układów. Panika podczas rozwijania w trakcie rozłączania przywraca już wygenerowane tokeny, nie nieszcząc elementów.
- Zero rozgałężeń platformowych: brak jakiejkolwiek warunkowej kompilacji zależnej od platformy; wykrywanie, przypisywanie rdzeni i przebudzenie są implementowane przez poszczególne backendy systemowe.
- Eksport po pojedynczej ścieżce: wszystkie publiczne typy są importowane bezpośrednio z korzenia crate, np. `hio_trait::UdpBatch`.
- Kompilacyjne asercje układu: `assert_size!` i `assert_align!` służą do zafiksowania rozmiaru bajtowego i wyrównania kluczowych struktur.

## Użycie i interfejsy

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Pełny przykład zobacz w [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfejsy

Cechy buforów, scatter/gather i przetwarzania partii są `unsafe`: implementator musi gwarantować stabilność adresu przez cały czas trwania pożyczki oraz pełną własność alokacji przez token.

### Przekazanie bufora

`IoBuf` – bufor tylko do odczytu.

- `as_init`: zainicjalizowany przedrostek.
- `buf_ptr` / `buf_len` / `is_empty`: adres, długość i test pustości przedrostka.
- `into_raw`: rozłącza na token właściciela, adres i długość.
- `from_raw`: odtawia bufor z tokenu, akceptując tokeny z obu ścieżek rozłączania – odczytu i zapisu.

`IoBufMut` – bufor do zapisu, dziedziczący `IoBuf` i `SetLen`.

- `as_uninit`: niezainicjalizowany widok na pełną pojemność.
- `buf_mut_ptr` / `buf_cap`: adres do zapisu i łączna pojemność.
- `into_raw_mut`: rozłącza na token, adres do zapisu i pełną pojemność.

`SetLen` – reguluje widzialną zainicjalizowaną długość.

- `set_len`: nowa długość nie może przekraczać pojemności; bajty pod nią muszą być zainicjalizowane; bufor bez wolnej pojemności pozostaje w pełni widoczny.

`IoBuf` zaimplementowany dla `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` i `&'static str`; `IoBufMut` i `SetLen` wyłącznie dla pierwszych trzech.

### Scatter/gather

`IoSliceRaw` i `IoSliceMutRaw` to elementy tablicy `#[repr(C)]` odpowiadające `iovec`, każdy dostarcza pustą stałą `EMPTY`; układ `WSABUF` jest inny, wymaga przekształcenia pole po polu.

`IoVecBuf` – wektor buforów tylko do odczytu.

- `vec_len` / `total_len`: liczba elementów i suma zainicjalizowanych długości.
- `into_raw_vec`: zapisuje `min(vec_len, dst_li.len())` elementów tablicy, zwraca zapisaną liczbę.
- `from_raw`: odtawia kontener z tokenu.

`IoVecBufMut` – wektor buforów do zapisu.

- `vec_len` / `total_cap`: liczba elementów i suma pojemności.
- `into_raw_mut_vec`: zapisuje `min(vec_len, dst_li.len())` elementów tablicy do zapisu.
- `from_raw`: odtawia kontener z tokenu.
- `set_vec_len`: przydziela całkowitą długość sekwencyjnie, kolejne elementy ustawia na zero.

`[B; N]` trzyma token na stosie; `Vec<B>` i `Box<[B]>` nadpisują in place, gdy układ tokenu i elementu jest identyczny; w przypadku różniących się układów tworzy się osobną tablicę tokenów.

### Przetwarzanie partii danych

`UdpBatch` – partia datagramów do wysłania w pojedynczym wywołaniu.

- `batch_len` / `batch_cap`: bieżąca liczba datagramów i maksymalna liczba slotów.
- `into_raw_batch`: jednocześnie zapisuje elementy tablicy obciążenia i adresy docelowe, liczba zapisanych to minimum `batch_len`, tablicy obciążenia i tablicy adresów.
- `from_raw_batch`: odtawia partię z tokenu.

`UdpBatchMut` – partia datagramów do odebrania w pojedynczym wywołaniu.

- `batch_len` / `batch_cap`: liczba slotów i maksymalna liczba slotów.
- `into_raw_mut_batch`: zapisuje elementy tablicy obciążenia do zapisu.
- `from_raw_mut_batch`: odtawia partię z tokenu.
- `set_batch_len`: aplikuje metadane sekwencyjnie, niezgłoszone końcowe sloty ustawia na zero, nie zmienia `batch_len`.

`UdpPktMeta` – metadane zakończenia pojedynczego datagramu.

- `addr`: adres źródłowy przy odbiorze lub adres docelowy przy wysyłce.
- `len`: długość obciążenia.
- `gso_seg`: rozmiar segmentu w bajtach zgłaszany przez offload po stronie odbioru, nie liczba segmentów.
- `ecn`: bit ECN (Explicit Congestion Notification) datagramu.

### Topologia sprzętowa i przypisywanie rdzeni

`Topology` opisuje logiczne rdzenie dostępne dla procesu i zgodnie z strategią rozmieszczenia wybiera docelowe rdzenie do przypisania.

- `probe`: wykrywa topologię lokalną.
- `allowed_cpu_li`: podzbiór rdzeni, na których może działać proces; uwzględnia już ograniczenia kontenera `cpuset` i `taskset`.
- `select_core_li`: wybiera zgodnie z `Placement` co najwyżej `cnt` rdzeni; gdy `cnt` wynosi 0 lub zbiór dostępnych jest pusty, zwraca pustą tablicę.
- `pin_current` / `pin_verify`: przypisuje bieżący wątek do wybranych rdzeni i weryfikuje odczytując wstecz.

`Placement` domyślnie `PerfCoreFirst`: najpierw wszystkie wątki główne rdzeni wydajnościowych, potem wątki główne rdzeni energooszczędnych, na końcu uzupełnienie braci hyperthreading obu rodzajów rdzeni; `Auto` najpierw wypełnia rdzenie fizyczne, potem braterskie, bez rozróżniania big.LITTLE; `PinList` zachowuje kolejność wywołującego, odrzuca identyfikatory spoza zbioru dozwolonych, powtórzone identyfikatory pozostawia tylko z pierwszego wystąpienia.

`CpuInfo` zapisuje `id`, `kind` (`Perf` / `Eff`), `numa` i `smt_group`; wątki tego samego rdzenia fizycznego współdzielą `smt_group`. `CoreId` i `NumaId` to odpowiadające im typy identyfikatorów.

### Przebudzenie międzyrdzeniowe i bilety destrukcji

Każdy rdzeń wykluczająco posiada własny stan zadania `!Send`; inne rdzenie i zewnętrzne wątki nie mogą go zwolnić. `DropTicket` jedynie zwraca wskaźnik i funkcję zwalniającą do rdzenia tworzącego, gdzie wątek tego rdzenia ją wykonuje.

- `RemoteWake`: `wake` przerywa pętlę zdarzeń rdzenia docelowego; `wake_from_core` domyślnie przekazuje do `wake`, backend może zainstalować ścieżkę bezpośredniego wysłania.
- `DropReturn::send_ticket`: producent zwraca bilet do rdzenia docelowego; w razie niepowodzenia odbiera bilet i może ponowić próbę lub odłożyć zwolnienie do momentu, gdy rdzeń właściciela będzie osiągalny.
- `WakeSink`: kolejka biletów po stronie rdzenia docelowego; `drop_return` pobiera uchwyt producenta, `drain_ticket_li` wykonuje kolejne i zwraca liczbę, `has_pending` informuje pętlę główną, czy wymaga opróżnienia; zamknięcie musi wykonać lub posiadać bilet – porzucenie oznacza wyciek chronionej przez niego alokacji.
- `DropTicket`: niebezpieczny `new` opakowujący wskaźnik i funkcję zwalniającą, `exec_on_owner` wykonuje na rdzeniu właściciela; ani `Copy`, ani `Drop` – ten sam bilet nie może zostać wykonany dwukrotnie, porzucenie to jawny wyciek, a nie ciche zwolnienie na niewłaściwym wątku.

### Platforma i sieci ogólne

`Platform` wybiera backend raz, powiązując `Topo`, `Wake` i `Driver`.

- `probe_topo`: wykrywa topologię sprzętową.
- `new_driver`: tworzy na podstawie `DriverCfg` sterownik pętli zdarzeń i uchwyt przebudzenia; sterownik zwracany jest jako `Rc` i pozostaje w wątku, który go utworzył.

`IoDriver` jest obsługiwany przez wątek jednego rdzenia.

- `flush_submit`: submituje kolejkowane operacje, zwraca liczbę przekazaną do jądra; ile operacji trafia w każdej rundzie, decyduje `submit_all`.
- `submit_wait`: najpierw submituje, potem czeka na zakończenie; `None` czeka na zakończenie, przebudzenie lub sygnał, `Some` ogranicza czas oczekiwania.
- `reclaim_idle`: hak zwalania w trybie bezczynności, ok. raz na sekundę; domyślnie pusta implementacja.
- `local_wake`: pobiera uchwyt przebudzenia dla danej pętli.

`DriverCfg` opisuje pojemność pierścieni, wspólny dla wszystkich backendów.

- Domyślnie `sq_cap` = 256, `cq_mult` = 2, `fixed_fd_cap` = 0, `submit_all` = `true`.
- `cq_mult` to mnożnik kolejki zakończonych względem kolejki submitowanej; wartość większa niż 1 pozwala absorbować zakończenia docierające, gdy pętla jest zajęta.
- Gdy `fixed_fd_cap` = 0, wyłączany jest stały rejestr deskryptora; backend wraca do submitowania deskryptora operacja po operacji.
- Gdy `submit_all` jest prawdziwy, w każdej rundzie submituje się wszystkie kolejkowane operacje; inaczej – partiami.

`NetDriver` nad `IoDriver` definiuje wyłącznie uchwyt i pulę buforów.

- Typy powiązane: `UnboundSock` przenaszalny między wątkami, `Sock` i `BufPool` trzymany przez sterownik oraz `ManagedBuf` pobierany z puli.
- `sock_open` / `sock_adopt`: pierwszy otwiera i konfiguruje nienarejestrowany uchwyt w wątku sterownika, zwrócony `UnboundSock` jest przenaszalny między wątkami; drugi przejmuje w wątku docelowego rdzenia, każdy uchwyt może być przejęty tylko raz.
- `sock_from_std_tcp` / `sock_from_std_udp`: przejmuje połączony lub przypięty uchwyt biblioteki standardowej, bez otwierania deskryptora ponownie.
- `buf_pool_new`: tworzy pulę buforów: `buf_cap` buforów po `buf_len` bajtów.
- `sock_close`: zamyka uchwyt i kończy po zwolnieniu deskryptora przez jądro.
- `sock_drop`: umowa synchronicznego dekonstruowania, domyślnie bezpośrednio porzuca uchwyt. Dekonstrukcja wyższego poziomu odbywa się przez nią w wątku wywołującym, zwalniając zasoby bez alokacji — bez kolejkowania zadań i bez wymagania, by pętla zdarzeń działała; backend może ją nadpisać, by natychmiast zwrócić wpis do rejestru lub slot gotowości.

`Domain` to `V4` / `V6`, `from_addr` wyznacza rodzinę z adresu. `SockType` to `Stream` / `Dgram`. `SockCfg` opisuje opcje otwarcia: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` i `v6_only`; domyślnie wszystkie wyłączone lub `None`, decyduje system.

### Prostopadłe protokoły i sterownik plików

`TcpDriver` nad `NetDriver` dostarcza operacje na strumieniu bajtów.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: zwraca nienarejestrowany uchwyt i adres strony przeciwnej; uchwyt zostanie później przejęty przez `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: drugi pozwala dołączyć pierwszy segment obciążenia do negocjacji połączenia; backend nieposiadający takiej możliwości wysyła go po zakończeniu połączenia.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ostatni pobiera bezpośrednio z puli `ManagedBuf`, nie zwracając liczby bajtów.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: gdy zero-copy jest niedostępne, cofa się do zwykłego wysyłania; zwraca liczbę bajtów przekazanych do jądra, bez gwarancji braku kopiowania.
- `tcp_shutdown`: półzamknięcie lub pełne zamknięcie zgodnie z `Shutdown`.

`AsDriverSock<D>` wystawia ze opakowania gniazda sterownik i uchwyt: `driver` zwraca `&Rc<D>`, `driver_sock` zwraca `&D::Sock`.

`KtlsKey` przechowuje materiał kluczy offloadu TLS jądra: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` i `seq`; `key_slice` / `iv_slice` zwracają jedynie aktywne bajty; `Debug` ukrywa klucz; destrukcja zeruje przez zapis volatile. `KtlsVersion` to `Tls12` / `Tls13`, `KtlsCipher` to `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` zapewnia opcjonalny offload: domyślnie `ktls_raw_fd` zwraca `None`, `install_ktls` zwraca brak wsparcia; `&T` i `&mut T` przekazywane automatycznie.

`UdpDriver` oferuje zarówno ścieżkę asynchroniczną, jak i nieblokującą.

- `udp_bind` / `udp_connect` / `udp_local_addr`; po połączeniu dostępne tańsze wywołania datagramu połączonych.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend może zaakceptować, ale zignorować; `gso_max_seg` to liczba bajtów obciążenia na segment, 1 oznacza niedostępność.
- `udp_recv_from` / `udp_send_to`: pojedynczy datagram.
- `udp_recv_batch` / `udp_send_batch`: zwracają liczbę datagramów, nie bajtów.
- `udp_send_gso`: dzieli na ciągłe segmenty o rozmiarze `seg_size`, zwraca łączną liczbę bajtów obciążenia, nie liczbę segmentów.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: próbują raz; `None` zwracane jest wyłącznie dla `WouldBlock` lub `EAGAIN`.

`UdsDriver` unifikuje lokalne strumienie przez ścieżkę.

- `uds_bind`: tworzy i przypina uchwyt nasłuchiwania; trzymany bezpośrednio przez sterownik.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Atoma przesyłanie i odbieranie listy natywnych uchwytów wraz z komunikatem.

`WatchDriver` i `MountWatchDriver` integrują monitorowanie systemu oraz zmiany montowania woluminów w wspólnym cyklu zdarzeń.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` oraz `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` oraz `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` i `TtyDriver` zapewniają międzyplatformowy kontrakt startu procesów i trybu terminala, przy czym `ProcSignal` obejmuje `Interrupt`, `Terminate`, `Kill`, `Suspend` oraz `Resume`.

`FsDriver` nad `IoDriver` dostarcza operacje na plikach i katalogach.

- `direct_supported`: domyślnie `false`; gdy prawdziwe, to wywołujący próbuje `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: konsumuje uchwyt; ponowne użycie po zamknięciu to błąd kompilacji.
- `file_drop`: umowa synchronicznego dekonstruowania, domyślnie bezpośrednio porzuca uchwyt. Dekonstruowanie `File` odbywa się przez nią w wątku wywołującym, zwalniając zasoby bez alokacji, tworząc podwójny tor z `file_close`; backend może ją nadpisać, by synchronicznie zwrócić deskryptor i stan blokad.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` opisuje opcje otwarcia: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` i `mode`; domyślnie brak żądania uprawnień, `mode` domyślnie `0o666`. Gdy backend nie obsługuje `direct`, otwarcie kończy się błędem – nie ma cichego buforowania; `no_cache` może być zignorowane.

`SyncMode`: `Data`, `Barrier` i `Full`; ostatni najsilniejszy – gdy urządzenie słabsze, wykonuje mocniejszy flush możliwy do uzyskania i zgłasza sukces. `Advise`: `DontNeed`, `Sequential` i `Random`.

`FileStat` zawiera `size`, `is_file`, `is_dir` i `mtime_ns`; czas modyfikacji to nanosekundy ze znakiem, mogące być przed epoką. `DirEntry` zawiera `name`, `is_file` i `is_dir`; `name_str` zwraca `None`, gdy nazwa nie jest UTF-8.

`AsDriverFile<D>` wystawia `driver` i `driver_file`. `SendFileDriver` wymaga jednocześnie `TcpDriver` i `FsDriver`; `send_file_raw` przesyła zakres pliku do uchwytu strumienia, zwracając liczbę przeniesionych bajtów.

### Cechy strumieniowe i hooki rozgarniania

Cechy strumieniowe jedynie pożyczają własność; zwracane future nie mają ograniczenia `Send`; `use<..>` precyzyjnie przechwytuje pożyczki, więc typy opakowujące mogą trzymać `&mut` przez `.await`.

`AsyncReadRent` sekwencyjnie czyta do własnego bufora.

- `read`: przy sukcesie `Ok(n)` mieści się w `0..=buf_cap()`; bufor ma te `n` bajtów jako zainicjalizowany przedrostek; `Ok(0)` oznacza koniec wejścia lub brak pojemności.
- `read_vec`: sekwencyjnie zapisuje przez elementy, równoważne jednemu `read` na sklejonym buforze.
- `&mut T` przekazywany automatycznie.

`AsyncWriteRent` sekwencyjnie pisze z własnego bufora.

- `write`: jedno wywołanie – co najwyżej jeden submit; krótki licznik jest normalny; `Ok(0)` oznacza pusty bufor lub koniec akceptacji po stronie odbiorcy.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` przekazywany automatycznie.

`AsyncReadAtRent` czyta w przesunięciu przez `&self`, nie przesuwając kursora pliku; `&T` i `&mut T` przekazywane automatycznie.

`AsyncWriteAtRent` zapisuje w przesunięciu przez `&mut self`, wyłączając, by uniknąć przeplatań; `&mut T` przekazywane automatycznie.

`AsyncReadManaged` pożycza okno tylko do odczytu, unikając kopiowania bajt po bajcie.

- `fill_buf`: zwraca natychmiast dostępne do odczytu okno; puste okno oznacza koniec wejścia; podczas pożyczki strumień jest zablokowany.
- `consume`: wycofuje `amt` bajtów od początku poprzedniego okna; nie może przekraczać długości okna – implementacja może obciąć lub wywołać panikę.
- `&mut T` przekazywany automatycznie.

`LocalSpawn` kolejkuje spakowane zadanie na rdzeniu, do którego należy; zadanie nie jest `Send` i może przechwytywać jednowątkowy stan, np. `Rc` i `RefCell`; `&T` i `Rc<T>` przekazywane automatycznie.

`Clock` odczytuje monotoniczne nanosekundy z rdzenia, do którego należy; początek jest dowolny, porównanie możliwe tylko z odczytami tego samego zegara; `&T` i `Rc<T>` przekazywane automatycznie.

`ReclaimHook` subskrybuje niskoczęstotliwościowe zwalnianie w trybie bezczynności pętli; `on_reclaim` przyjmuje `now_ns`, a hook decyduje, ile stanu zwolnić; metoda przyjmuje `&self`, można zarejestrować bezpośrednio jako `Rc<dyn ReclaimHook>`; `&T` i `Rc<T>` przekazywane automatycznie.

### Błędy i wyniki

`BufResult<T, B>` to `(io::Result<T>, B)`; nawet przy niepowodzeniu bufor jest zwracany razem, można bezpośrednio dekonstruować przez `let (res, buf)`.

`TraitError` obejmuje `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` i `InvalidArg`; konwertowalny do `io::Error`: `Io` przechodzi bez zmian, pozostałe warianty mapują się odpowiednio na `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` i `InvalidInput`.

`assert_size!` zafiksuje rozmiar bajtowy w czasie kompilacji: `assert_size!(T, 64)` – dokładnie 64; `assert_size!(T <= 24)` – tylko zakazuje przekroczenia 24.

`assert_align!` zafiksuje wyrównanie w czasie kompilacji: `assert_align!(T, 64)` – wyrównanie ma wynosić dokładnie 64 bajty.
