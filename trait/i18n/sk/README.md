[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Purá kontraktová vrstva hio runtime, pokrývajúca predanie bufferov, scatter-gather I/O, spracovanie dátových partií, hardvérovú topológiu, medzijadrové budenie, ako aj rozhrania platforiem, protokolov a súborových ovládačov.

Počas prebiehajúceho dokončeného systémového volania je potrebné stále držať buffere, preto `IoBuf` rozdelí buffere na vlastnícky token a adresu a dĺžku, ktoré kernel vyžaduje; po návrate volania sa buffere znova zostavia z tokenu.

Tokeny s rovnakým rozmiestvením priamo prepíšu pôvodný halový buffere; rozklad aj obnova nevytvoria ďalšie alokácie. Ak rozmiestvenie tokenov nie je rovnaké, použije sa samostatná tabuľka tokenov a pri unwind sa obnovia už rozložené prvky.

## Kľúčové vlastnosti

- Žiadne externé závislosti: len štandardná knižnica, chyby a diagnostika písané ručne, pre priehľadné presmerovanie vyšším vrstvám.
- Jeden buffere = nula ďalších alokácií: rozklad `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` a vlastných fixných rámcov iba prevádza vlastníctvo.
- Priebežné prepisovanie kontajnerov: `Vec<B>` a `Box<[B]>` pri rovnakom rozmiestvení tokenov a prvkov priamo prepíšu pôvodný halový buffere; pri odlišnom rozmiestvení sa alokuje samostatná tabuľka tokenov. Panika (unwind) počas rozkladu obnoví už vytvorené tokeny bez úniku prvkov.
- Žiadne platformové odľutovanie: neobsahuje žiadne podmienené platformové kompilovanie; detekcia, viazanie na jadro a budenie implementujú jednotlivé systémové backendy.
- Jednoduchý export: všetky verejné typy sa importujú priamo z koreňa crate, napr. `hio_trait::UdpBatch`.
- Kompilačné aserty rozmiestvenia: `assert_size!` a `assert_align!` slúžia na fixáciu bytovej veľkosti a zarovnania kľúčových štruktúr.

## Použitie a rozhranie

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

Úplnú ukážku nájdete v [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Rozhranie

Charakteristiky bufferov, scatter-gather a batch spracovania sú `unsafe`: implementátor musí zabezpečiť stabilitu adresy počas požičania a token musí plne držať vlastníctvo alokácie.

### Predanie bufferov

`IoBuf` – buffere iba na čítanie.

- `as_init`: inicializovaný prefix.
- `buf_ptr` / `buf_len` / `is_empty`: adresa, dĺžka a test prázdnosti prefixu.
- `into_raw`: rozklad na vlastnícky token, adresu a dĺžku.
- `from_raw`: obnovenie bufferu z tokenu; akceptuje tokeny z oboch ciest rozkladu (čítanie aj zápis).

`IoBufMut` – buffere na zápis, dedí od `IoBuf` a `SetLen`.

- `as_uninit`: neinitializovaný pohľad na celkovú kapacitu.
- `buf_mut_ptr` / `buf_cap`: zapisovateľná adresa a celková kapacita.
- `into_raw_mut`: rozklad na token, zapisovateľnú adresu a celkovú kapacitu.

`SetLen` – úprava viditeľnej inicializovanej dĺžky.

- `set_len`: nová dĺžka nesmie presiahnuť kapacitu, bajty do nej musia byť inicializované; buffere bez zostávajúcej kapacity si zachováva celkovú viditeľnosť.

`IoBuf` je implementovaný pre `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` a `&'static str`; `IoBufMut` a `SetLen` sú implementované iba pre prvé tri typy.

### Scatter-gather

`IoSliceRaw` a `IoSliceMutRaw` sú položky `#[repr(C)]` zodpovedajúce `iovec`; každá poskytuje konštantu prázdnej položky `EMPTY`. Rozmiestvenie `WSABUF` je iné, vyžaduje poľovú konverziu.

`IoVecBuf` – vektor bufferov iba na čítanie.

- `vec_len` / `total_len`: počet prvkov a súčet inicializovaných dĺžok.
- `into_raw_vec`: zapíše `min(vec_len, dst_li.len())` položiek, vráti zapísaný počet.
- `from_raw`: obnovenie kontajnera z tokenu.

`IoVecBufMut` – vektor bufferov na zápis.

- `vec_len` / `total_cap`: počet prvkov a súčet kapacít.
- `into_raw_mut_vec`: zapíše `min(vec_len, dst_li.len())` zapisovateľných položiek.
- `from_raw`: obnovenie kontajnera z tokenu.
- `set_vec_len`: postupne priraďuje celkovú dĺžku, nasledujúce prvky sa nulujú.

`[B; N]` umiestňuje token na stek; `Vec<B>` a `Box<[B]>` pri rovnakom rozmiestvení tokenov a prvkov prepisujú priebežne, pri odlišnom vytvoria samostatnú tabuľku tokenov.

### Spracovanie dátových partií

`UdpBatch` – partia datagramov odoslaných v jednom vyvolaní.

- `batch_len` / `batch_cap`: aktuálny počet datagramov a maximálny počet slotov.
- `into_raw_batch`: súčasne zapíše položky záťaže a cieľové adresy; zapísaný počet je minimum z `batch_len`, počtu položiek záťaže a počtu položiek adries.
- `from_raw_batch`: obnovenie partie z tokenu.

`UdpBatchMut` – partia datagramov prijatých v jednom vyvolaní.

- `batch_len` / `batch_cap`: počet slotov a maximálny počet slotov.
- `into_raw_mut_batch`: zapíše zapisovateľné položky záťaže.
- `from_raw_mut_batch`: obnovenie partie z tokenu.
- `set_batch_len`: postupne aplikuje metadáta, nehlásené koncové sloty sa nulujú; `batch_len` sa nezmení.

`UdpPktMeta` – metadáta dokončenia pre jeden datagram.

- `addr`: zdrojová adresa pri prijímaní alebo cieľová adresa pri odoslaní.
- `len`: dĺžka záťaže.
- `gso_seg`: veľkosť segmentu v bajtoch hlásená offload stranou prijímania, nie počet segmentov.
- `ecn`: bit explicitného oznámenia拥塞 (ECN) datagramu.

### Hardvérová topológia a viazanie na jadro

`Topology` popisuje logické jadrá dostupné procesu a podľa stratégie umiestnenia vyberá cieľ viazania na jadro.

- `probe`: detekcia lokálnej topológie.
- `allowed_cpu_li`: podmnožina jadier, na ktorých môže proces spievať; zahŕňa obmedzenia kontajnera `cpuset` a `taskset`.
- `select_core_li`: podľa `Placement` vyberie najviac `cnt` jadier; ak `cnt` je 0 alebo dostupný súbor je prázdny, vráti prázdny zoznam.
- `pin_current` / `pin_verify`: viaže aktuálne vlákno na zadané jadro a overuje spätným čítaním.

`Placement` – predvolené `PerfCoreFirst`: najprv všetky hlavné vlákna výkonnostných jadier, potom hlavné vlákna energeticky efektívnych jadier, naposledy doplní SMT bratrance oboch druhov jadier; `Auto` najprv zaplní fyzické jadrá, potom bratrancovské jadrá, bez rozlíšenia veľkých a malých jadier; `PinList` zachová poradie volajúceho, zahodí čísla mimo dostupného súboru, duplikované čísla ponecháva iba prvé vyskytnutie.

`CpuInfo` zaznamenáva `id`, `kind` (`Perf` / `Eff`), `numa` a `smt_group`; vlákna na rovnakom fyzickom jadre zdieľajú `smt_group`. `CoreId` a `NumaId` sú zodpovedajúce identifikačné typy.

### Medzijadrové budenie a lístky na uvoľnenie

Každé jadro má výhradný `!Send` stav úlohy; iné jadrá a externé vlákna ho nemôžu uvoľniť. `DropTicket` pošle len ukazovateľ a jeho funkciu uvoľnenia späť na vytvárajúce jadro, kde ho vykoná vlákno tohto jadra.

- `RemoteWake`: `wake` preruší eventovú slučku cieľového jadra; `wake_from_core` predvolene presmeruje do `wake`, backend môže špecializovať na priamu cestu odoslania.
- `DropReturn::send_ticket`: výrobca pošle lístok späť na cieľové jadro; pri zlyhaní si lístok zoberie naspäť, môže skúsiť znova alebo nechať uvoľniť až vtedy, keď bude majiteľské jadro dostupné.
- `WakeSink`: fronta lístkov na strane cieľového jadra; `drop_return` získa úchyt výrobcu, `drain_ticket_li` postupne vykoná a vráti počet, `has_pending` slúži hlavnej slučke na rozhodnutie, či treba frontu vyprázdniť; uzatvorenka musí buď lístok vykonať alebo ho držať – zahodenie znamená únik chránenej alokácie.
- `DropTicket`: nebezpečný `new` obalenie ukazovateľa a funkcie uvoľnenia; `exec_on_owner` vykoná na majiteľskom jadre. Nie je ani `Copy` ani `Drop`, ten istý lístok sa nedá vykonať dvakrát; zahodenie je explicitný únik, nie tiché uvoľnenie na chybnom vlákne.

### Platforma a spoločná sieť

`Platform` vyberie backend raz a prepojí `Topo`, `Wake` a `Driver`.

- `probe_topo`: detekcia hardvérovej topológie.
- `new_driver`: podľa `DriverCfg` vytvorí ovládač eventovej slučky a úchyt budenia; ovládač sa vráti ako `Rc` a zostane na vlákne, ktoré ho vytvorilo.

`IoDriver` poháňa vlákno viazané na jedno jadro.

- `flush_submit`: odosieta odložené operácie, vráti počet odovzdaný kernelu; koľko sa odosieta v každej slučke určuje `submit_all`.
- `submit_wait`: najprv odosieta, potom čaká na dokončenie; `None` čaká na dokončenie, budenie alebo signál, `Some` obmedzí dobu čakania.
- `reclaim_idle`: hák na uvoľňovanie voľného priestoru, približne raz za sekundu, predvolene prázdna implementácia.
- `local_wake`: získanie úchytu budenia pre danú slučku.

`DriverCfg` popisuje kapacitu kruhových buffa a je univerzálny naprieč backendmi.

- Predvolené hodnoty: `sq_cap` = 256, `cq_mult` = 2, `fixed_fd_cap` = 0, `submit_all` = `true`.
- `cq_mult` je násobok dĺžky dokončovacej fronty oproti odosielajúcej fronte; hodnota väčšia ako 1 umožňuje absorbovať dokončenia prichádzajúce počas zaneprázdnenia slučky.
- Ak `fixed_fd_cap` je 0, pevná registrácia deskriptorov je vypnutá; backend sa vráti k odosielaniu deskriptorov po jednotlivých operáciách.
- Ak `submit_all` je `true`, každá slučka odosieta všetky odložené operácie; inak sa odosieta v dávkach.

`NetDriver` nad `IoDriver` definuje len úchyty a pool bufferov.

- Prepojené typy: `UnboundSock` presuniteľný naprieč vlákni, `Sock` a `BufPool` držané ovládačom, `ManagedBuf` získaný z poolu.
- `sock_open` / `sock_adopt`: prvý otvorí a nakonfiguruje neregistrovaný úchyt na vlákne ovládača, vrátený `UnboundSock` sa dá presunúť naprieč vlákni; druhý preberá na cieľovom jadre, každý úchyt sa preberá len raz.
- `sock_from_std_tcp` / `sock_from_std_udp`: preberajú pripojený alebo viazaný úchyt zo štandardnej knižnice, bez opätovného otvárania deskriptora.
- `buf_pool_new`: vytvorí pool bufferov – `buf_cap` kusov po `buf_len` bajtov.
- `sock_close`: zatvorí úchyt a dokončí až po uvoľnení deskriptora kernelom.
- `sock_drop`: Synchronná deštrukčná zmluva, predvolene okamžite zahodí handle. Deštrukcia na hornej vrstve cez neho v volajúcom vlákne uvoľní bez pridelenia, nezaradzuje úlohy do frontu ani nevyžaduje, aby bežala slučka udalostí; backend ju môže prepísať, aby okamžite vrátil registráciu alebo pripravený slot.

`Domain` – `V4` / `V6`, `from_addr` určí rodinu z adresy. `SockType` – `Stream` / `Dgram`. `SockCfg` popisuje možnosti pri otváraní: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` a `v6_only`; predvolene vše vypnuté alebo `None`, rozhoduje systém.

### Kolmé protokoly a súborové ovládače

`TcpDriver` nad `NetDriver` poskytuje operácie s bajtovým tokom.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: vráti neregistrovaný úchyt a adresu protistrany; úchyt sa neskôr preberie `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: druhý dokáže niesť prvý kus záťaže v rámci handshake; backends, ktoré to nedokážu, pošlú ho po dokončení pripojenia.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: posledný získa `ManagedBuf` priamo z poolu a už nevracia počet bajtov.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: ak je nulové kopírovanie nedostupné, prepadá sa na bežné odoslanie; vráti počet bajtov odovzdaných kernelu, bez záruky, že sa nedokopírovalo.
- `tcp_shutdown`: podľa `Shutdown` polovičné alebo plné uzavretie.

`AsDriverSock<D>` z obalu socketu odhaľuje ovládač a úchyt: `driver` vráti `&Rc<D>`, `driver_sock` vráti `&D::Sock`.

`KtlsKey` uchováva kľúčový materiál pre offload TLS v kerneli: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` a `seq`; `key_slice` / `iv_slice` vráti iba platné bajty; `Debug` kľúče skryje; deštrukcia nuluje volatílnym zápisom. `KtlsVersion` – `Tls12` / `Tls13`, `KtlsCipher` – `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` poskytuje voliteľný offload: predvolene `ktls_raw_fd` vráti `None`, `install_ktls` vráti nepodporované; `&T` a `&mut T` sa presmerujú automaticky.

`UdpDriver` ponúka súčasne asynchrónnu a neblokujúcu cestu.

- `udp_bind` / `udp_connect` / `udp_local_addr`; po pripojení sú dostupné lacnejšie volania pripojených datagramov.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend môže prijať a ignorovať; `gso_max_seg` je počet bajtov záťaže na segment, 1 znamená nedostupné.
- `udp_recv_from` / `udp_send_to`: jeden datagram.
- `udp_recv_batch` / `udp_send_batch`: vráti počet datagramov, nie počet bajtov.
- `udp_send_gso`: rozdelí podľa `seg_size` na po sebe idúce segmenty; vráti celkový počet bajtov záťaže, nie počet segmentov.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: skúsi sa len raz; iba `WouldBlock` alebo `EAGAIN` vráti `None`.

`UdsDriver` unifikuje lokálne toky cez cesty.

- `uds_bind`: vytvorí a viaže počúvajúci úchyt, držaný priamo ovládačom.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：atomicky odosiela a prijíma zoznamy natívnych úchytok spolu so správami.

`WatchDriver` a `MountWatchDriver` integrujú monitorovanie systému a zmeny pripájania zväzkov do tej istej slučky udalostí.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` a `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` a `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）.

`ProcSpawnDriver` a `TtyDriver` poskytujú medziplatformovú zmluvu o spúšťaní procesov a o terminálovom režime, pričom `ProcSignal` zahŕňa `Interrupt`, `Terminate`, `Kill`, `Suspend` a `Resume`.

`FsDriver` nad `IoDriver` poskytuje operácie so súbormi a adresármi.

- `direct_supported`: predvolene `false`; ak je `true`, volajúci skúsi `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: spotrebuje úchyt; použitie po zatvorení je kompilačná chyba.
- `file_drop`: Synchronná deštrukčná zmluva, predvolene okamžite zahodí handle. Pri deštrukcii `File` cez neho v volajúcom vlákne uvoľní bez pridelenia; spolu s `file_close` tvoria dva kanály; backend ju môže prepísať, aby synchronne vrátil deskriptor a stav zámočkovania.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` popisuje možnosti otvorenia: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` a `mode`; predvolene sa nepožaduje žiadne oprávnenie, `mode` predvolene `0o666`. Ak backend nesplní `direct`, otvorenie zlyhá – nenastí tiché bufferovanie; `no_cache` sa môže ignorovať.

`SyncMode` – `Data`, `Barrier` a `Full`; `Full` je najsilnejšie, ak zariadenie podporuje slabšiu úroveň, vykoná sa najväčšie dostupné odčíslenie a hlási sa úspech. `Advise` – `DontNeed`, `Sequential` a `Random`.

`FileStat` obsahuje `size`, `is_file`, `is_dir` a `mtime_ns`; čas úpravy je signifikované nanosekundy, môže byť pred epochou. `DirEntry` obsahuje `name`, `is_file` a `is_dir`; `name_str` vráti `None`, ak názov nie je UTF-8.

`AsDriverFile<D>` odhaľuje `driver` a `driver_file`. `SendFileDriver` vyžaduje súčasne `TcpDriver` a `FsDriver`; `send_file_raw` odosla súborový rozsah na tokový úchyt a vráti počet prenesených bajtov.

### Tokové charakteristiky a harmonizačné háky

Tokové charakteristiky len požičiavajú vlastníctvo; vrátené future neobsahujú obmedzenie `Send`, `use<..>` presne zachytí požičania, preto obalové typy môžu cez `.await` držať `&mut`.

`AsyncReadRent` postupne číta do vlastného bufferu.

- `read`: pri úspechu `Ok(n)` leží v rozsahu `0..=buf_cap()`, buffere má `n` bajtov ako inicializovaný prefix; `Ok(0)` znamená koniec vstupu alebo neposkytnutú kapacitu.
- `read_vec`: zapíše postupne naprieč prvkami, ekvivalentné jednému `read` nad spojeným bufferom.
- `&mut T` sa presmeruje automaticky.

`AsyncWriteRent` postupne zapisuje z vlastného bufferu.

- `write`: jedno vyvolanie odosieta najviac raz, kratší počet je bežný; `Ok(0)` znamená prázdny buffere alebo že prijímač už nepriberá.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` sa presmeruje automaticky.

`AsyncReadAtRent` číta s `&self` na posune, bez posúvania súborového kurzora; `&T` aj `&mut T` sa presmerujú.

`AsyncWriteAtRent` zapisuje s `&mut self` na posune, výhradné drženie proti prekrýzavaniu; `&mut T` sa presmeruje.

`AsyncReadManaged` požičia iba na čítanie okno, čím sa vyhne kopírovanie po bajtoch.

- `fill_buf`: vráti okamžite čitateľné okno; prázdne okno znamená koniec vstupu; počas požičania sa tok už nedá pohnúť.
- `consume`: stiahne `amt` bajtov z hlavy predchádzajúceho okna; nesmie presiahnuť dĺžku okna; implementácia môže orezať alebo vyvolať paniku.
- `&mut T` sa presmeruje automaticky.

`LocalSpawn` zaradí na vlastné jadro zabalenú úlohu; úloha nemá `Send`, môže zachytiť jednovláknové stavy ako `Rc` a `RefCell`; `&T` a `Rc<T>` sa presmerujú.

`Clock` číta monotónne nanosekundy z vlastného jadra; nulový bod je ľubovôľný, porovnávať sa dajú iba čítania z toho istého hodín; `&T` a `Rc<T>` sa presmerujú.

`ReclaimHook` sa odoberá na nízkočastotné uvoľňovanie voľného priestoru slučky; `on_reclaim` prijme `now_ns` a hák rozhodne, koľko stavu sa uvoľní; metóda berie `&self`, dá sa registrovať priamo ako `Rc<dyn ReclaimHook>`; `&T` a `Rc<T>` sa presmerujú.

### Chyby a výsledky

`BufResult<T, B>` je `(io::Result<T>, B)`; aj pri zlyhaní sa buffere vráti spolu, možno ho priamo dekonštruovať ako `let (res, buf)`.

`TraitError` pokrýva `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` a `InvalidArg`; dá sa previesť na `io::Error`: `Io` sa prenesie ako je, ostatné varianty sa mapujú príslušne na `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` a `InvalidInput`.

`assert_size!` fixuje bytovú veľkosť v kompilačnej fáze: `assert_size!(T, 64)` vyžaduje presne 64, `assert_size!(T <= 24)` iba zakazuje viac ako 24.

`assert_align!` fixuje zarovnanie v kompilačnej fáze: `assert_align!(T, 64)` vyžaduje zarovnanie presne na 64 bajtov.
