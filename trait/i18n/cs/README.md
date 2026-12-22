[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Čistá kontraktová vrstva hio runtime – pokrývá předávání bufferů, scatter-gather, zpracování datagramových dávek, hardwarovou topologii, mezijadrové budení a rozhraní ovladačů platformy, protokolů a souborů.

Dokoná systémová volání vyžadují, aby se buffer držel po celou dobu jejich průběhu. Proto `IoBuf` rozklade buffer na majitelův token a adresu a délku, které jádro potřebuje; po návratu volání se buffer z tokenu znovu sestaví.

Tokeny se stejným rozvržením přepíší původní heap buffer přímo na místě; rozklad a obnovení nevyžadují žádnou další alokaci. Když rozvržení tokenu se neshoduje, použije se samostatná tabulka tokenů a při rozbalení se obnoví již rozložené prvky.

## Základní vlastnosti

- Nula externích závislostí: pouze standardní knihovna, chyby a diagnostika jsou ručně implementované a transparentně předávané vyšším vrstvám.
- Jeden buffer s nulou dalších alokací: rozklad `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` i vlastních pevných rámů pouze předává vlastnictví.
- Kontejnery se přepisují na místě: `Vec<B>` a `Box<[B]>` přepíší původní heap buffer přímo, když se rozvržení tokenu a prvku shodují; tabulka tokenů se alokuje zvlášť pouze při odlišném rozvržení. Panik při rozkladu v průběhu obnoví již vytvořené tokeny, žádný prvek se neztratí.
- Nula platformních odvětví: neobsahuje žádné podmíněné kompilace podle platformy; detekci, vazbu jader a budení implementuje každý systémový backend.
- Export jedné cesty: všechny veřejné typy se importují přímo z kořene crate, např. `hio_trait::UdpBatch`.
- Kontrole rozvržení v době kompilace: `assert_size!` a `assert_align!` slouží k fixaci bajtové velikosti a zarovnání klíčových struktur.

## Použití a rozhraní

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

Kompletní ukázka viz [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Rozhraní

Rozhraní bufferů, scatter-gather i dávkového zpracování jsou `unsafe`: implementující musí garantovat stabilitu adresy po celou dobu požičení a že token plně vlastní alokaci.

### Předávání bufferů

`IoBuf` – buffer jen pro čtení.

- `as_init` – inicializovaná předpona.
- `buf_ptr` / `buf_len` / `is_empty`: adresa, délka a test prázdnosti předpony.
- `into_raw` – rozklad na majitelův token, adresu a délku.
- `from_raw` – obnovení bufferu z tokenu; přijímá tokeny z obou rozkladových cest (čtení i zápis).

`IoBufMut` – zápisový buffer, dědí z `IoBuf` a `SetLen`.

- `as_uninit` – nezpracovaný pohled na celou kapacitu.
- `buf_mut_ptr` / `buf_cap`: zápisová adresa a celková kapacita.
- `into_raw_mut` – rozklad na token, zápisovou adresu a celkovou kapacitu.

`SetLen` – úprava viditelné inicializované délky.

- `set_len`: nová délka nesmí překročit kapacitu; bajty pod ní musí být inicializovány; buffer bez zbývající kapacity zůstává plně viditelný.

`IoBuf` je implementován pro `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` a `&'static str`; `IoBufMut` a `SetLen` pouze pro první tři.

### Scatter-gather

`IoSliceRaw` a `IoSliceMutRaw` jsou položky `#[repr(C)]` odpovídající `iovec`, každá s konstantou prázdné položky `EMPTY`; rozvržení `WSABUF` se liší a vyžaduje polevé pole převod.

`IoVecBuf` – vektor bufferů jen pro čtení.

- `vec_len` / `total_len`: počet prvků a součet inicializovaných délek.
- `into_raw_vec` – zapiše `min(vec_len, dst_li.len())` položek a vrátí jejich počet.
- `from_raw` – obnovení kontejneru z tokenu.

`IoVecBufMut` – zápisový vektor bufferů.

- `vec_len` / `total_cap`: počet prvků a součet kapacit.
- `into_raw_mut_vec` – zapiše `min(vec_len, dst_li.len())` zápisových položek.
- `from_raw` – obnovení kontejneru z tokenu.
- `set_vec_len` – distribuuje celkovou délku postupně, další prvky se nulují.

`[B; N]` umísťuje token na zásobník; `Vec<B>` a `Box<[B]>` přepisují na místě, když se rozvržení tokenu a prvku shodují, jinak vytvoří samostatnou tabulku tokenů.

### Zpracování datagramových dávek

`UdpBatch` – dávka datagramů odeslaných jedním voláním.

- `batch_len` / `batch_cap`: aktuální počet datagramů a maximální počet slotů.
- `into_raw_batch` – najednou zapiše položky payloadu i cílové adresy; počet zapsaných je minimum z `batch_len`, tabulky payloadu a tabulky adres.
- `from_raw_batch` – obnovení dávky z tokenu.

`UdpBatchMut` – dávka datagramů přijatých jedním voláním.

- `batch_len` / `batch_cap`: počet slotů a maximální počet slotů.
- `into_raw_mut_batch` – zapiše zápisové položky payloadu.
- `from_raw_mut_batch` – obnovení dávky z tokenu.
- `set_batch_len` – aplikuje metadata postupně, neohlášené koncové sloty se nulují, `batch_len` se nemění.

`UdpPktMeta` – dokončovací metadata jednoho datagramu.

- `addr`: zdrojová adresa při přijímání nebo cílová adresa při odesílání.
- `len`: délka payloadu.
- `gso_seg`: velikost segmentu v bajtech hlášená odloadem na přijímací straně, ne počet segmentů.
- `ecn`: bit explicitního oznámení kongesce datagramu.

### Hardwarová topologie a vazba jader

`Topology` popisuje logická jádra dostupná procesu a podle strategie umístění vybírá cíle vazby jader.

- `probe` – detekce lokální topologie.
- `allowed_cpu_li` – podmnožina jader, na kterých může proces běžet; již odráží omezení kontejneru `cpuset` a `taskset`.
- `select_core_li` – podle `Placement` vybere nejvýše `cnt` jader; když je `cnt` 0 nebo dostupná množina prázdná, vrací prázdnou tabulku.
- `pin_current` / `pin_verify`: váže aktuální vlákno k zadanému jádu a přečtením ověří.

`Placement` výchozí `PerfCoreFirst`: nejdřív hlavní vlákna všech výkonových jader, pak hlavní vlákna energeticky efektivních jader, nakonec doplní hyperthreadové sourozence obou typů; `Auto` nejdřív zaplní fyzická jádra a pak sourozenecká jádra, nerozlišuje výkonová a efektivní; `PinList` zachovává pořadí volajícího, zahazuje čísla mimo dostupnou množinu, opakovaná čísla ponechá jen první výskyt.

`CpuInfo` zaznamenává `id`, `kind` (`Perf` / `Eff`), `numa` a `smt_group`; vlákna na stejném fyzickém jádru sdílejí `smt_group`. `CoreId` a `NumaId` jsou odpovídající identifikační typy.

### Mezijadrové budení a destrukční ticket

Každé jádro má výhradní `!Send` stav svých úkolů; jiné jádro či vnější vlákno ho nemůže uvolnit. `DropTicket` vrátí pouze pointer a jeho uvolňovací funkci na jádro, které ho vytvořilo, a vykoná ji právě vlákno toho jádra.

- `RemoteWake`: `wake` přeruší cyklus událostí cílového jádra; `wake_from_core` výchozí forwarduje na `wake`, backend může specializovat přímou cestu.
- `DropReturn::send_ticket`: producent vrátí ticket na cílové jádro; při selhání ticket zůstane, lze zkoušet znovu nebo počkat, až bude jádro vlastníka dosažitelné.
- `WakeSink`: fronta ticketů na straně cílového jádra; `drop_return` vrací handl producenta, `drain_ticket_li` vykonává po jedné a vrací počet, `has_pending` umožňuje hlavnímu cyklu určit, zda je potřeba odolat; closure musí ticket buď vykonat, nebo ho držet – zahazení znamená únik alokace, kterou chrání.
- `DropTicket`: nebezpečné `new` obalí pointer a uvolňovací funkci; `exec_on_owner` vykoná na jádru vlastníka; není `Copy` ani `Drop`, stejný ticket nelze vykonat dvakrát, zahazení je explicitní únik, ne tiché uvolnění na chybném vlákně.

### Platforma a veřejná síť

`Platform` zvolí jeden backend a asociauje `Topo`, `Wake` a `Driver`.

- `probe_topo`: detekce hardwarové topologie.
- `new_driver`: podle `DriverCfg` vytvoří ovladač cyklu událostí a handl budení; ovladač se vrací jako `Rc` a zůstává ve vlákně, které ho vytvořilo.

`IoDriver` řídí jednojádrové vlákno.

- `flush_submit`: odešle zařazené operace a vrátí počet předaný jádru; kolik se každé kola odešle určuje `submit_all`.
- `submit_wait`: nejdřív odešle, pak čeká na dokončení; `None` čeká na dokončení, budení nebo signál, `Some` omezí délku čekání.
- `reclaim_idle`: hák pro uvolnění při nečinnosti, přibližně jednou za sekundu, výchozí prázdná implementace.
- `local_wake`: získá handl budení pro tento cyklus.

`DriverCfg` popisuje kapacitu front, univerzální napřícs backends.

- Výchozí `sq_cap` je 256, `cq_mult` je 2, `fixed_fd_cap` je 0, `submit_all` je `true`.
- `cq_mult` je násobek dokončovací fronty oproti odesílací frontě; hodnota větší než 1 absorbuje dokončení, která dorazí při zátěži cyklu.
- Když je `fixed_fd_cap` 0, deaktivuje se pevná registrace deskriptorů, backend se vrátí k posílání deskriptorů operace po operaci.
- Když je `submit_all` pravdivé, každé kolo odešle všechny zařazené operace, jinak se odesílají po dávkách.

`NetDriver` nad `IoDriver` definuje pouze handl a pool bufferů.

- Asociační typy: `UnboundSock` přesunoutelný napřícs vlákny, `Sock` a `BufPool` držené ovladačem, `ManagedBuf` vybraný z poolu.
- `sock_open` / `sock_adopt`: první otevře a nastaví neregistrovaný handl ve vlákně, kde běží ovladač, vrácený `UnboundSock` lze přesunout napřícs vlákny; druhé ho přebere na cílovém jádru, každý handl se přebere jen jednou.
- `sock_from_std_tcp` / `sock_from_std_udp`: přebere již připojený nebo vázaný handl standardní knihovny, neotevře deskriptor znovu.
- `buf_pool_new`: vytvoří pool `buf_cap` bufferů po `buf_len` bajtech.
- `sock_close`: zavře handl, dokončí se po uvolnění deskriptoru jádrem.
- `sock_drop`: synchronní destrukční smlouva, výchozí chování přímo zahodí handle. Destrukce na vyšší úrovni uvolní objekt v volajícím vlákně bez alokací, nezařazuje úlohy do fronty ani nevyžaduje, aby běhový cyklus byl v provozu; backend může přepsat pro okamžité vrácení rejstříku nebo hotového slotu.

`Domain` je `V4` / `V6`, `from_addr` určí rodinu podle adresy. `SockType` je `Stream` / `Dgram`. `SockCfg` popisuje možnosti otevření: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` a `v6_only`; výchozí vše vypnuté nebo `None`, systém rozhodne.

### Ortogonální protokoly a souborový ovladač

`TcpDriver` nad `NetDriver` poskytuje operace bytového proudu.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: vrátí neregistrovaný handl a adresu protějšku, handl později přebere `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: druhé může v ruce podání přenést první segment payloadu, backends, které to neumí, pošlou ho po dokončení spojení.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: poslední přímo vrací `ManagedBuf` z poolu, už nevrací počet bajtů.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: při nedostupnosti zero-copy se zpomalí na běžné odeslání, vrátí počet bajtů předaný jádru, nezávazuje nepřekopírování.
- `tcp_shutdown`: podle `Shutdown` uzavře polovinu nebo celou spojení.

`AsDriverSock<D>` z obalu soketu odhalí ovladač a handl: `driver` vrátí `&Rc<D>`, `driver_sock` vrátí `&D::Sock`.

`KtlsKey` ukládá klíčový materiál pro jádrový TLS odload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` a `seq`; `key_slice` / `iv_slice` vrací jen platné bajty; `Debug` maskuje klíč; destruktor používá volatile zápis na nulování. `KtlsVersion` je `Tls12` / `Tls13`, `KtlsCipher` je `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` poskytuje volitelný odload: výchozí `ktls_raw_fd` vrací `None`, `install_ktls` vrací nepodporováno, `&T` a `&mut T` forwardují automaticky.

`UdpDriver` nabízí asynchronní i neblokující cestu najednou.

- `udp_bind` / `udp_connect` / `udp_local_addr`; po spojení lze použít levnější volání pro připojené datagramy.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend může přijmout a ignorovat; `gso_max_seg` je počet bajtů payloadu na segment, 1 znamená nedostupné.
- `udp_recv_from` / `udp_send_to`: jednotlivý datagram.
- `udp_recv_batch` / `udp_send_batch`: vrací počet datagramů, ne bajtů.
- `udp_send_gso`: rozdělí podle `seg_size` na konsecutivní segmenty, vrací celkový počet bajtů payloadu, ne počet segmentů.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: zkusí jen jednou, pouze `WouldBlock` nebo `EAGAIN` vrací `None`.

`UdsDriver` unifikuje lokální proudy cestou.

- `uds_bind`: vytvoří a naváže posluchačský handl, přímo držený ovladačem.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Atomicky odesílá a přijímá seznamy nativních popisovačů spolu se zprávami.

`WatchDriver` a `MountWatchDriver` slučují systémové sledování a změny montáže svazků do stejné smyčky událostí.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` a `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` a `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` a `TtyDriver` poskytují kontrakty pro spouštění procesů a terminálové režimy napříč platformami, přičemž `ProcSignal` zahrnuje `Interrupt`, `Terminate`, `Kill`, `Suspend` a `Resume`.

`FsDriver` nad `IoDriver` poskytuje operace souborů a adresářů.

- `direct_supported`: výchozí `false`; když je pravdivé, volající se pokusí o `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: spotřebuje handl, použití po zavření je chybou kompilace.
- `file_drop`: synchronní destrukční smlouva, výchozí chování přímo zahodí handle. Při destrukci `File` se uvolní v volajícím vlákně bez alokací a tvoří s `file_close` dvojí kolej; backend může přepsat pro synchronní vrácení deskriptoru a stavu zámku.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` popisuje možnosti otevření: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` a `mode`; výchozí nevyžaduje žádná oprávnění, `mode` výchozí `0o666`. Když backend neumí `direct`, otevření selže a nebuduje tichě bufferovat; `no_cache` lze ignorovat.

`SyncMode` je `Data`, `Barrier` a `Full`, poslední je nejsilnější; když je zařízení slabší, provede nejsilnější dostupnou synchronizaci a nahlásí úspěch. `Advise` je `DontNeed`, `Sequential` a `Random`.

`FileStat` obsahuje `size`, `is_file`, `is_dir` a `mtime_ns`; čas úpravy je předznačeno v nanosekundách, může být před epochou. `DirEntry` obsahuje `name`, `is_file` a `is_dir`; `name_str` vrací `None`, když jméno není UTF-8.

`AsDriverFile<D>` odhaluje `driver` a `driver_file`. `SendFileDriver` vyžaduje současně `TcpDriver` i `FsDriver`; `send_file_raw` posílá souborový rozsah na stream handl, vrací počet přenesených bajtů.

### Prúdové rozhraní a hooky pro plánování

Prúdové rozhraní jen požičuje vlastnictví; vrácené future nemají omezení `Send`, `use<..>` přesně zachycuje požičení, proto obalovací typy mohou držet `&mut` napřícs `.await`.

`AsyncReadRent` čte postupně do vlastního bufferu.

- `read`: při úspěchu `Ok(n)` spadá do `0..=buf_cap()`, buffer má těchto `n` bajtů jako inicializovanou předponu; `Ok(0)` znamená konec vstupu nebo žádnou kapacitu.
- `read_vec`: zápis napřícs prvky postupně, ekvivalent jednomu `read` na zkoncateném bufferu.
- `&mut T` forwarduje automaticky.

`AsyncWriteRent` zapisuje postupně z vlastního bufferu.

- `write`: jedno volání zodešle nejvýše jednou, krátký počet je normální; `Ok(0)` znamená prázdný buffer nebo příjemná strana už nepřijímá.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` forwarduje automaticky.

`AsyncReadAtRent` čte s `&self` na posunu, neposouvá souborový kurzor; `&T` i `&mut T` forwardují.

`AsyncWriteAtRent` zapisuje s `&mut self` na posunu, výhradní aby se přezkryvaly; `&mut T` forwarduje.

`AsyncReadManaged` požičuje jen pro čtení okno, vyhýbá se bajtové kopii.

- `fill_buf`: vrátí okamžitě čitelné okno; prázdné okno znamená konec vstupu; během požičení se proud nepohybuje.
- `consume`: od z hlavy posledního okna odejde `amt` bajtů; nesmí překročit délku tohoto okna, implementace může zkrácovat nebo panikovat.
- `&mut T` forwarduje automaticky.

`LocalSpawn` zařadí na své jádro jeden zabalený úkol; úkol nemá `Send`, může zachytit `Rc` a `RefCell` a další jednoplátkový stav; `&T` i `Rc<T>` forwardují.

`Clock` čte monotonní nanosekundy z vlastního jádra; počátek libovolný, porovnat lze jen s čtením ze stejných hodin; `&T` i `Rc<T>` forwardují.

`ReclaimHook` se přihlásí k nízkofrekvenčnímu uvolnění při nečinnosti cyklu; `on_reclaim` přijímá `now_ns` a hák rozhodne, kolik stavu uvolnit; metody přijímají `&self`, lze registrovat přímo jako `Rc<dyn ReclaimHook>`; `&T` i `Rc<T>` forwardují.

### Chyby a výsledky

`BufResult<T, B>` je `(io::Result<T>, B)`; i při selhání se buffer vrací, lze přímo dekomponovat `let (res, buf)`.

`TraitError` pokrývá `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` a `InvalidArg`; lze převedout na `io::Error`: `Io` se prodluje takový, zbylé varianty se mapují na `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` a `InvalidInput`.

`assert_size!` v době kompilace fixuje bajtovou velikost: `assert_size!(T, 64)` přesně 64, `assert_size!(T <= 24)` jen zakazuje přes 24.

`assert_align!` v době kompilace fixuje zarovnání: `assert_align!(T, 64)` vyžaduje zarovnání přesně 64 bajtů.
