[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Strat de contracte pur al runtime-ului hio, acoperând transferul de buffer, scatter-gather, procesarea metadatelor de date, topologia hardware, trezirea inter-core, precum și interfețele de platformă, protocol și driver de fișiere.

În perioada de execuție a apelurilor de sistem de tip completare, bufferul trebuie încă deținut, așadar `IoBuf` descompune bufferul într-un token de posesionat și adresa și lungimea necesare nucleului; tokenul reconstituie bufferul după returnarea apelului.

Tokenurile cu același layout rescriu direct bufferul de heap original; descompunerea și reconstituirea nu generează alocări suplimentare. Când layoutul tokenului diferă, se recurge la o tabelă de tokenuri independentă, iar la desfășurare se restaurează elementele deja descompuse.

## Caracteristici principale

- Zero dependențe externe: doar biblioteca standard; erorile și diagnosticarea sunt scrise manual, pentru forwardare transparentă către straturile superioare.
- Zero alocări suplimentare pentru un singur buffer: descompunerea `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` și a cadrelor fixe personalizate transferă doar posesionatul.
- Rescriere in-place a containerelor: `Vec<B>` și `Box<[B]>` rescriu direct bufferul de heap original când tokenul și elementul au același layout; doar la layouturi diferite se alocă o tabelă de tokenuri separată; o panică în timpul descompunerii restaurează tokenurile deja generate, fără a pierde elemente.
- Zero ramuri de platformă: nu există nicio compilare condiționată per platformă; detectarea, legarea de nucleu și trezirea sunt implementate de backend-ul fiecărui sistem.
- Export pe un singur nivel: toate tipurile publice se importă direct din rădăcina crate, de exemplu `hio_trait::UdpBatch`.
- Asertații de layout la compilare: `assert_size!` și `assert_align!` fixează dimensiunea în octeți și alinierea structurilor cheie.

## Utilizare și interfețe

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

Demonstrarea completă: [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interfețe

Traiturile de buffer, scatter-gather și procesare în lot sunt toate `unsafe`: implementatorii trebuie să garanteze stabilitatea adresei pe toată durata împrumutului și ca tokenul să dețină integral posesionatul alocării.

### Transfer de buffer

`IoBuf` buffer doar pentru citire.

- `as_init`: prefixul inițializat.
- `buf_ptr` / `buf_len` / `is_empty`: adresa, lungimea și testul de golire a prefixului.
- `into_raw`: descompune în token de posesionat, adresă și lungime.
- `from_raw`: reconstituie bufferul din token, acceptând tokenuri provenite din ambele căi de descompunere (citire/scriere).

`IoBufMut` buffer de scriere, moștenind `IoBuf` și `SetLen`.

- `as_uninit`: vedere neinițializată a întregii capacități.
- `buf_mut_ptr` / `buf_cap`: adresa de scriere și capacitatea totală.
- `into_raw_mut`: descompune în token, adresă de scriere și capacitate totală.

`SetLen` ajustează lungimea inițializată vizibilă.

- `set_len`: noua lungime nu poate depăși capacitatea; octeții de sub ea trebuie să fie inițializați; un buffer fără capacitate rămasă rămâne cu toată porția vizibilă.

`IoBuf` este implementat pentru `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` și `&'static str`; `IoBufMut` și `SetLen` sunt implementate doar pentru primele trei.

### Scatter-gather

`IoSliceRaw` și `IoSliceMutRaw` sunt intrări `#[repr(C)]` corespunzătoare `iovec`, fiecare oferind constanta de intrare goală `EMPTY`; layoutul `WSABUF` diferă, necesitând convertire câmp cu câmp.

`IoVecBuf` vector de buffere doar pentru citire.

- `vec_len` / `total_len`: numărul de elemente și suma lungimilor inițializate.
- `into_raw_vec`: scrie `min(vec_len, dst_li.len())` intrări, returnând numărul scris.
- `from_raw`: reconstituie containerul din token.

`IoVecBufMut` vector de buffere de scriere.

- `vec_len` / `total_cap`: numărul de elemente și suma capacităților.
- `into_raw_mut_vec`: scrie `min(vec_len, dst_li.len())` intrări de scriere.
- `from_raw`: reconstituie containerul din token.
- `set_vec_len`: distribuie lungimea totală secvențial; elementele ulterioare sunt puse la zero.

`[B; N]` plasează tokenul pe stivă; `Vec<B>` și `Box<[B]>` rescriu in-place când tokenul și elementul au același layout, altfel se creează o tabelă de tokenuri separată.

### Procesare metadate de date

`UdpBatch` lot de datagrame transmise într-un singur apel.

- `batch_len` / `batch_cap`: numărul curent de datagrame și numărul maxim de sloturi.
- `into_raw_batch`: scrie simultan intrările de încărcătură și adresele destinație, numărul scris fiind minimul dintre `batch_len`, tabelul de încărcături și tabelul de adrese.
- `from_raw_batch`: reconstituie lotul din token.

`UdpBatchMut` lot de datagrame primite într-un singur apel.

- `batch_len` / `batch_cap`: numărul de sloturi și numărul maxim de sloturi.
- `into_raw_mut_batch`: scrie intrările de încărcătură de scriere.
- `from_raw_mut_batch`: reconstituie lotul din token.
- `set_batch_len`: aplică metadatele secvențial; sloturile din coadă neraportate sunt puse la zero, fără a modifica `batch_len`.

`UdpPktMeta` metadate de finalizare pentru o singură datagramă.

- `addr`: adresa sursă la primire sau adresa destinație la trimitere.
- `len`: lungimea încărcăturii.
- `gso_seg`: mărimea în octeți a segmentului raportată de descărcarea la primire, nu numărul de segmente.
- `ecn`: bitul de notificare explicită a înghițirii (ECN) al datagraamei.

### Topologie hardware și legare de nucleu

`Topology` descrie nucleele logice disponibile procesului și selectează obiectivul de legare în funcție de strategia de plasare.

- `probe`: detectează topologia locală.
- `allowed_cpu_li`: submulțimea de nuclee pe care poate rula procesul, reflectând restricțiile de `cpuset` și `taskset` ale containerului.
- `select_core_li`: selectează până la `cnt` nuclee conform `Placement`; returnează listă goală dacă `cnt` este 0 sau mulțimea disponibilă este vidă.
- `pin_current` / `pin_verify`: leagă firul curent de nucleul specificat și verifică prin rereghere.

`Placement` implicit `PerfCoreFirst`: mai întâi primește firele principale ale tuturor nuclee de performanță, apoi firele principale ale nuclee de eficiență, în final completând cu frații hyperthreading ai ambele tipuri de nuclee; `Auto` umple mai întâi nucleele fizice, apoi folosește nucleele-frate, fără a distinge nuclee mari/mici; `PinList` păstrează ordinea apelantului, elimină numerele din afara mulțimii disponibile, iar numerele duplicate păstrează doar prima apariție.

`CpuInfo` înregistrează `id`, `kind` (`Perf` / `Eff`), `numa` și `smt_group`; firele de pe același nucleu fizic partajă `smt_group`. `CoreId` și `NumaId` sunt tipurile de identificare corespunzătoare.

### Trezire inter-core și bilet de eliberare

Fiecare nucleu deține exclusiv starea sa `!Send` de task; nucleele diferite și firele externe nu o pot elibera. `DropTicket` trimite înapoi doar pointerul și funcția sa de eliberare către nucleul creator, care o execută.

- `RemoteWake`: `wake` interrupe bucla de evenimente a nucleului țintă; `wake_from_core` implicit forwardiază la `wake`, backend-ul poate specializa pe calea directă.
- `DropReturn::send_ticket`: producătorul trimite biletul înapoi către nucleul țintă; la eșec, biletul se preia și poate fi reîncercat sau lăsat până când nucleul proprietar devine accesibil pentru eliberare.
- `WakeSink`: coadă de bilete pe partea nucleului țintă; `drop_return` obține manecheta producătorului, `drain_ticket_li` execută fiecare bilet și returnează numărul, `has_pending` permite buclei principale să verifice dacă trebuie eliberate bilete; closure-ul trebuie să execute sau să dețină biletul, abandonul constituie o pierdere a alocării pazașe.
- `DropTicket`: `new` nesiguros împachetează pointerul și funcția de eliberare, `exec_on_owner` execută pe nucleul proprietar; nu este `Copy` nici `Drop`, același bilet nu poate fi executat de două ori; abandonul este o pierdere explicită, nu o eliberare silențioasă pe firul greșit.

### Platformă și rețea comună

`Platform` selectează un backend o singură dată, asociind `Topo`, `Wake` și `Driver`.

- `probe_topo`: detectează topologia hardware.
- `new_driver`: creează driverul buclei de evenimente și manecheta de trezire conform `DriverCfg`; driverul se returnează ca `Rc` și rămâne pe firul care l-a creat.

`IoDriver` este drivat de un fir pe un singur nucleu.

- `flush_submit`: trimite operațiile din coadă, returnând numărul transmis nucleului; numărul trimis pe fiecare rundă este determinat de `submit_all`.
- `submit_wait`: trimite mai întâi, apoi așteaptă finalizarea; `None` așteaptă finalizare, trezire sau semnal, `Some` limitează durata așteptării.
- `reclaim_idle`: hook de recuperare în timpul idle, aproximativ o dată pe secundă, implicit implementare goală.
- `local_wake`: obține manecheta de trezire a acestei bucle.

`DriverCfg` descrie capacitățile inelelor, comună tuturor backend-urilor.

- Implicit `sq_cap` este 256, `cq_mult` este 2, `fixed_fd_cap` este 0, `submit_all` este `true`.
- `cq_mult` este multiplicatorul cozii de finalizare față de coada de transmitere; o valoare > 1 absoarbe finalizările care ajung când bucla este ocupată.
- Când `fixed_fd_cap` este 0, înregistrarea fixă a descriptorilor este dezactivată; backend-ul recurge la trimiterea descriptorilor pe fiecare operație.
- Când `submit_all` este adevărat, fiecare rundă trimite toate operațiile din coadă; altfel, le trimite pe loturi.

`NetDriver` extinde `IoDriver` definind doar manechete și pool de buffere.

- Tipuri asociații: `UnboundSock` mobil între fire, `Sock` și `BufPool` deținute de driver, `ManagedBuf` extras din pool.
- `sock_open` / `sock_adopt`: primul deschide și configurează o manechetă nenenregistrată pe firul driverului, `UnboundSock` returnat poate fi mutat între fire; al doilea preia pe firul nucleului țintă, fiecare manechetă fiind preluată o singură dată.
- `sock_from_std_tcp` / `sock_from_std_udp`: preia manechete standard librării deja conectate sau legate, fără a redeschide descriptorul.
- `buf_pool_new`: creează un pool de `buf_cap` buffere de `buf_len` octeți.
- `sock_close`: închide manecheta, finalizând după ce nucleul eliberează descriptorul.
- `sock_drop`：contract de distrugere sincronă, în mod implicit abandonează direct handle-ul. Distrugerea de la nivel superior eliberează fără alocări pe firul de apelant prin intermediul său, nu enfilează sarcini și nu impune ca bucla de evenimente să ruleze; backendul poate suprascrie pentru a restitui imediat registrul sau slotul disponibil.

`Domain` este `V4` / `V6`, `from_addr` determină familia din adresă. `SockType` este `Stream` / `Dgram`. `SockCfg` descrie opțiunile la deschidere: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` și `v6_only`; implicit toate sunt dezactivate sau `None`, lăsând decizia sistemului.

### Protocoale ortogonale și driver de fișiere

`TcpDriver` extinde `NetDriver` cu operații de flux de octeți.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: returnează o manechetă nenenregistrată și adresa partenerului; manecheta va fi preluată ulterior prin `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: al doilea poate transporta prima porțiune de încărcătură în handshake; backend-urile care nu pot o trimit după finalizarea conexiunii.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ultima returnează direct un `ManagedBuf` din pool, fără a mai raporta numărul de octeți.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: când zero-copy nu este disponibil, recurge la trimitere obișnuită; returnează octeții transmiși nucleului, fără a garanta ne-copiarea.
- `tcp_shutdown`: închidere parțială sau completă conform `Shutdown`.

`AsDriverSock<D>` expune driverul și manecheta dintr-un wrapper de socket: `driver` returnează `&Rc<D>`, `driver_sock` returnează `&D::Sock`.

`KtlsKey` stochează materialul cheii pentru descărcarea TLS în nucleu: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` și `seq`; `key_slice` / `iv_slice` returnează doar octeții validați; `Debug` ascunde cheia; distrugerea zeroiază prin scrieri volatile. `KtlsVersion` este `Tls12` / `Tls13`, `KtlsCipher` este `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` oferă descărcare opțională: implicit `ktls_raw_fd` returnează `None`, `install_ktls` raportează ne-suportat; `&T` și `&mut T` forwardează automat.

`UdpDriver` oferă atât calea asincronă, cât și calea non-blockantă.

- `udp_bind` / `udp_connect` / `udp_local_addr`; după conectare, apelurile de datagramă conectată sunt mai ieftine.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend-ul poate accepta și ignora; `gso_max_seg` este numărul de octeți de încărcătură per segment, 1 indicând indisponibilitate.
- `udp_recv_from` / `udp_send_to`: o singură datagramă.
- `udp_recv_batch` / `udp_send_batch`: returnează numărul de datagrame, nu octeți.
- `udp_send_gso`: împarte în segmente continue de `seg_size`, returnând octeții totali de încărcătură, nu numărul de segmente.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: încearcă o singură dată; doar `WouldBlock` sau `EAGAIN` returnează `None`.

`UdsDriver` unifică fluxurile locale pe bază de cale.

- `uds_bind`: creează și leagă manecheta de ascultare, ținută direct de driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: transmite și primește atomic liste de handle-uri native odată cu mesajele.

`WatchDriver` și `MountWatchDriver` integrează monitorizarea sistemului și modificările de montare a volumelor în aceeași buclă de evenimente.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` și `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` și `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` și `TtyDriver` oferă contracte de generare a proceselor și de mod terminal pe mai multe platforme, în care `ProcSignal` acoperă `Interrupt`, `Terminate`, `Kill`, `Suspend` și `Resume`.

`FsDriver` extinde `IoDriver` cu operații de fișiere și directoare.

- `direct_supported`: implicit `false`; dacă este adevărat, apelantul încearcă `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consumă manecheta; utilizarea după închidere este eroare la compilare.
- `file_drop`：contract de distrugere sincronă, în mod implicit abandonează direct handle-ul. La distrugerea `File`, eliberează fără alocări pe firul de apelant prin intermediul său, formând un drum dublu cu `file_close`; backendul poate suprascrie pentru a restitui sincronic descriptorul și starea de blocare.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` descrie opțiunile de deschidere: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` și `mode`; implicit nu se solicită nicio permisiune, `mode` implicit este `0o666`. Dacă backend-ul nu poate satisface `direct`, deschiderea eșuează, nu tamponează silențios; `no_cache` poate fi ignorat.

`SyncMode` este `Data`, `Barrier` și `Full`; ultimul este cel mai puternic, pe dispozitive mai slabe se execută cea mai puternică sincronizare disponibilă și se raportează succes. `Advise` este `DontNeed`, `Sequential` și `Random`.

`FileStat` conține `size`, `is_file`, `is_dir` și `mtime_ns`; data de modificare este în nanosecunde cu semn, posibil anterioară epocii. `DirEntry` conține `name`, `is_file` și `is_dir`; `name_str` returnează `None` dacă numele nu este UTF-8.

`AsDriverFile<D>` expune `driver` și `driver_file`. `SendFileDriver` cere simultan `TcpDriver` și `FsDriver`; `send_file_raw` transferă o porțiune de fișier către manecheta de flux, returnând octeții transferați.

### Traituri de flux și hook-uri de programare

Traiturile de flux împrumută doar posesionatul; future-urile returnate nu au constrângere `Send`; `use<..>` captează precis împrumuturile, astfel încât tipurile de wrapper pot deține `&mut` peste `.await`.

`AsyncReadRent` citește secvențial într-un buffer propriu.

- `read`: la succes, `Ok(n)` se află în `0..=buf_cap()`; bufferul are acești `n` octeți ca prefix inițializat; `Ok(0)` indică sfârșitul intrării sau lipsa de capacitate.
- `read_vec`: scrie secvențial peste elemente, echivalent cu o singură `read` pe bufferul concatenat.
- `&mut T` forwardare automată.

`AsyncWriteRent` scrie secvențial dintr-un buffer propriu.

- `write`: un apel trimite cel mult o dată; numărare scurtă este normală; `Ok(0)` indică buffer gol sau primire încetată.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` forwardare automată.

`AsyncReadAtRent` citește la un offset cu `&self`, fără a avansa cursorul fișierului; `&T` și `&mut T` forwardează.

`AsyncWriteAtRent` scrie la un offset cu `&mut self`, exclusiv pentru a evita intercalarea; `&mut T` forwardare.

`AsyncReadManaged` împrumută o fereastră doar pentru citire, evitând copierea octet cu octet.

- `fill_buf`: returnează fereastra imediat lizibilă; fereastra goală indică sfârșitul intrării; în timpul împrumutului fluxul nu se mai poate mișca.
- `consume`: retrage `amt` octeți din capul ferestrei anterioare; nu poate depăși lungimea ferestrei; implementarea poate trunchia sau panic.
- `&mut T` forwardare automată.

`LocalSpawn` pune în coadă un task imbinat pe nucleul de apartenență; taskul nu este `Send` și poate captura stări single-thread precum `Rc` și `RefCell`; `&T` și `Rc<T>` forwardare.

`Clock` citește nanosecunde monotone de pe nucleul de apartenență; originea este arbitrară, comparabilă doar cu aceleași ceasuri; `&T` și `Rc<T>` forwardare.

`ReclaimHook` abonează o recuperare idle de joasă frecvență a buclei; `on_reclaim` primește `now_ns` și hook-ul decide câtă stare se eliberează; metoda ia `&self`, înregistrabil direct ca `Rc<dyn ReclaimHook>`; `&T` și `Rc<T>` forwardare.

### Erori și rezultate

`BufResult<T, B>` este `(io::Result<T>, B)`; chiar la eșec, bufferul se returnează împreună; se poate decompune direct cu `let (res, buf)`.

`TraitError` acoperă `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` și `InvalidArg`; se convertește în `io::Error`: `Io` trene passthrough, celelalte variante se mapează pe `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` și `InvalidInput`, respectiv.

`assert_size!` fixează dimensiunea în octeți la compilare: `assert_size!(T, 64)` impune exact 64, `assert_size!(T <= 24)` interzice doar depășirea a 24.

`assert_align!` fixează alinierea la compilare: `assert_align!(T, 64)` cere aliniere exact de 64 octeți.
