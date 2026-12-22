[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

A hio runtime tiszta szerződési rétege; lefedi a puffertátadást, a scatter-gather-t, az adatbatch-kezelést, a hardver-topológiát, a magok közti ébresztést, valamint a platform-, protokoll- és fájl-driver interfészeket.

A befejezés alapú rendszerhívás futása alatt a pufferrel rendelkezni kell, ezért az `IoBuf` a puffert tulajdonosi tokenné és a kernel által igényelt cím- és hosszává szedi, a hívás visszatérte után pedig a tokennel állítja vissza.

Az azonos elrendezésű token közvetlenül átirja az eredeti heap-puffert; a szétválasztás és visszaállítás nem eredményez extra allokaíót. Ha a token elrendezése eltér, külön tokentáblát használ, és a panik-szétbontásnál a már keletkezett elemeket visszaállítja.

## Főbb tulajdonságok

- Nincs külső függőség: csak a standard könyvtár, hibák és diagnosztika kézzel írva, a felső rétegek átlátszóan továbbíthatják.
- Egyetlen pufferrel zéró extra allokaíó: a `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` és egyedi fixméretű keretek szétválasztása kizárólag tulajdonátvitelt jelent.
- Konténerek helyi átírása: a `Vec<B>` és `Box<[B]>` token- és elemlayout egyezésekor közvetlenül átirja az eredeti heap-puffert, eltérő layout esetén külön tokentáblát rendel; ha a szétválasztás közben panik-szétbontás történik, a már keletkező tokeneket visszaállítja, nem szivárog elem.
- Zéró platform-ág: nem jelenik meg platformfüggő kondicionális fordítás; a felderítés, magkötés és ébresztés az egyes rendszer-backendek felelőssége.
- Egyutas export: minden publikus típust közvetlenül a crate gyökérjéből importálunk, pl. `hio_trait::UdpBatch`.
- Fordítási idejű layout-igazítás: az `assert_size!` és `assert_align!` a kulcsfontosságú struktúrák byte-méretét és igazítását rögzíti.

## Használat és interfész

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

Teljes demót a [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) fájlban talál.

## Interfész

Puffer, scatter-gather és batch traitek mind `unsafe`: az implementációnak garantálnia kell a cím stabilitását a kölcsön tartama alatt, és hogy a token a teljes allokaíó tulajdonosa.

### Puffertátadás

`IoBuf` csakolvasó puffer.

- `as_init`: inicializált prefix.
- `buf_ptr` / `buf_len` / `is_empty`: a prefix címe, hossza és űrségellenőrzése.
- `into_raw`: szétválasztás tulajdonosi tokenné, címmé és hosszává.
- `from_raw`: tokennel visszaállítja a puffert; elfogad mind a read, mind a write útvonalon keletkezett tokent.

`IoBufMut` írható puffer, örököli az `IoBuf`-ot és a `SetLen`-t.

- `as_uninit`: a teljes kapacitás nem inicializált nézete.
- `buf_mut_ptr` / `buf_cap`: írható cím és összkapacitás.
- `into_raw_mut`: szétválasztás tokenné, írható címmé és teljes kapacitássá.

`SetLen` a látható inicializált hosszának beállítása.

- `set_len`: az új hossz nem haladhatja meg a kapacitást, az alatta lévő byte-ok inicializáltnak kell lenniük; ha nincs szabad kapacitás, a puffer teljes hossza marad látható.

`IoBuf` implementáció: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` és `&'static str`; `IoBufMut` és `SetLen` csak az első háromra.

### Scatter-Gather

`IoSliceRaw` és `IoSliceMutRaw` a megfelelő `iovec` `#[repr(C)]` elemei, mindegyik `EMPTY` üres konstansot nyújt; a `WSABUF` más elrendezése miatt mezőnkénti konverzió szükséges.

`IoVecBuf` csakolvasó puffervektor.

- `vec_len` / `total_len`: elemek száma és inicializált hosszok összege.
- `into_raw_vec`: `min(vec_len, dst_li.len())` elemet ír, visszatéríti az írt darabszámot.
- `from_raw`: tokennel visszaállítja a kontent.

`IoVecBufMut` írható puffervektor.

- `vec_len` / `total_cap`: elemek száma és kapacitások összege.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` írható elemet ír.
- `from_raw`: tokennel visszaállítja a kontent.
- `set_vec_len`: sorrendben osztja szét a teljes hosszt, a maradék elemeket nulláz.

`[B; N]` a tokent a stacken helyezi; `Vec<B>` és `Box<[B]>` token- és elemlayout egyezésekor helyben ír, eltérőnél külön tokentáblát készít.

### Adatbatch-kezelés

`UdpBatch` egyetlen hívás keretében küldött datagram-batch.

- `batch_len` / `batch_cap`: a jelenlegi datagramok száma és a maximális slotok száma.
- `into_raw_batch`: egyszerre írja a payload-elemeket és a célcímeket, az írt mennyiség a `batch_len`, a payload-tábla és a cím-tábla minimuma.
- `from_raw_batch`: tokennel visszaállítja a batch-t.

`UdpBatchMut` egyetlen hívás keretében fogadott datagram-batch.

- `batch_len` / `batch_cap`: slotok száma és maximális slotok száma.
- `into_raw_mut_batch`: írható payload-elemeket ír.
- `from_raw_mut_batch`: tokennel visszaállítja a batch-t.
- `set_batch_len`: sorrendben alkalmazza a metadatumot, a be nem jelentett vég-slopokat nulláz, nem változtatja a `batch_len`-t.

`UdpPktMeta` egyetlen datagram befejezési metadátuma.

- `addr`: fogadásnál a forráscím, küldésnél a célcím.
- `len`: a payload hossza.
- `gso_seg`: a fogadási oldali offload által jelentett szakasz byte-mérete, nem a szakaszok száma.
- `ecn`: a datagram ECN (explicit congestion notification) bitje.

### Hardver-topológia és magkötés

`Topology` leírja a folyamatnak elérhető logikai magokat, és a helyezési stratégia szerint választja ki a magkötési célt.

- `probe`: a helyi topológia felderítése.
- `allowed_cpu_li`: a folyamat futtatható magjainak halmaza, tükrözi a konténer `cpuset` és `taskset` korlátjait.
- `select_core_li`: a `Placement` szerint legfeljebb `cnt` magot választ; `cnt = 0` vagy üres elérhető halmaz esetén üres listát ad.
- `pin_current` / `pin_verify`: a jelenlegi szálat a megadott maghoz köti, és visszaméréssel ellenőriz.

`Placement` alapértelmezése `PerfCoreFirst`: először az összes teljesítménymag főszálát, aztán az energiatakarékos magok főszálait, végül a hiperthreaded testvéreket pótja mindkét típusból; `Auto` először az összes fizikai magot tölti ki, aztán a testvérmagokat, nem különbözteti meg nagy és kis magot; `PinList` megtartja a hívó sorrendjét, elhagyja az elérhető halmazon kívüli azonosítókat, ismétlődő azonosítókból csak az elsőt tartja meg.

`CpuInfo` rögzíti az `id`, `kind` (`Perf` / `Eff`), `numa` és `smt_group` mezőket; az ugyanazon fizikai mag szálai megosztják az `smt_group`-ot. A `CoreId` és a `NumaId` a megfelelő azonosító típusok.

### Magok közti ébresztés és destruktorkupon

Minden mag saját `!Send` feladathelyzetét kizárólagosan birtokolja, más magok és külső szálak nem engedik le. A `DropTicket` csupán a mutatót és a felszabadító függvényt küldi vissza a létrehozó magra, amelyet annak a szálja hajt végre.

- `RemoteWake`: a `wake` megszakítja a célmag eseménykörforgását; a `wake_from_core` alapértelmezésben a `wake`-ra forwardeli, a backend közvetlen útvonalra specializálható.
- `DropReturn::send_ticket`: a producer a kupont visszaküldi a célmagra; hiba esetén visszakéri, újrapróbálható, vagy megvárja, amíg a tulajdonos mag elérhetővé válik.
- `WakeSink`: a célmag oldali kupon-sor; a `drop_return` a producer kezeltét adja, a `drain_ticket_li` darabonként hajtja végre és visszatéríti a számot, a `has_pending` a főciklusnak mutatja, kell-e kiüríteni; a callback-nek le kell kezelnie vagy tartania a kupont, eldobása annak a kezelt allokaíót szivárog.
- `DropTicket`: az unsafe `new` csomagolja a mutatót és a felszabadító függvényt, az `exec_on_owner` a tulajdonos magon hajtja végre; sem `Copy`, sem `Drop`, ugyanaz a kupon kétszer nem hajtatható végre, eldobása explicit szivárgás, nem pedig csendes felszabadítás a rossz szíten.

### Platform és közös hálózati

`Platform` egy backendet választ, és összekapcsolja a `Topo`, `Wake` és `Driver`-t.

- `probe_topo`: a hardver-topológia felderítése.
- `new_driver`: a `DriverCfg` alapján létrehozza az eseménykörforgás-vezérlőt és az ébresztési kezeletet; a vezérlő `Rc`-ként tér vissza és a létrehozó szíten marad.

`IoDriver` egyetlen magon futó szál hajtja.

- `flush_submit`: beküldi a sorban álló műveleteket, visszatéríti a kernelnek átadott darabszámot; a körforgásonkénti mennyiséget a `submit_all` határozza meg.
- `submit_wait`: először beküld, aztán befejezésre vár; `None`-nél befejezésre, ébresztésre vagy jelre vár, `Some`-nél korlátozott időre.
- `reclaim_idle`: inaktivus felvétel hurok, másodpercenként egyszer, alapértelmezett üres implementáció.
- `local_wake`: az adott körforgás ébresztési kezeltét adja.

`DriverCfg` a gyűrű kapacitását írja le, backend-függetlenül alkalmazható.

- Alapértelmezetten `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` a befejezési sor és a beküldési sor aránya; 1-nél nagyobb értékkel a körforgás elfoglalt időszaka alatt érkező befejezéseket is befogad.
- `fixed_fd_cap` 0 esetén kikapcsol a deskriptor rögzített regisztráció, a backend műveletről műveletre adja be a deskriptorokat.
- `submit_all` igazán minden körforgásban az összes sorban álló művelet beküldése, egyébként tömbökre osztva.

`NetDriver` az `IoDriver` fölé csak kezeltet és pufferkészletet definiál.

- Kapcsolódó típusok: szálak közt mozgatható `UnboundSock`, a vezérlő által birtokolt `Sock` és `BufPool`, valamint a készletből kivett `ManagedBuf`.
- `sock_open` / `sock_adopt`: az előbbi a vezérlő szálán nyit és konfigurál egy nem regisztrált kezeletet, a visszatérő `UnboundSock` szálak közt mozgatható; az utóbbi a célmag szálán veszi át, minden kezeletet csak egyszer.
- `sock_from_std_tcp` / `sock_from_std_udp`: meglévő, összekötött vagy megkötött standard könyvtárus kezeletet vesz át, nem nyit újra deskriptort.
- `buf_pool_new`: `buf_cap` darab `buf_len` byte-os pufferkészletet hoz létre.
- `sock_close`: lezárja a kezeletet, a kernel deskriptor-felszabadítása után készül el.
- `sock_drop`：szinkron destruktálási szerződés, alapértelmezetten közvetlenül eldobja a kezelőt. A felső szintű destruktálás ezen keresztül nulla allokalációval szabadítja fel a hívó szálban, nem sorba helyezi a feladatokat, és nem követeli meg az eseményciklus futását sem; a backend felülírhatja, hogy azonnal visszaadhassa a regisztrációs táblát vagy a kész slotot.

`Domain`: `V4` / `V6`, `from_addr` a cím alapján határozza meg a családot. `SockType`: `Stream` / `Dgram`. `SockCfg` a megnyitáskor elérhető opciókat írja le: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` és `v6_only`; alapértelmezésben mind ki van kapcsolva vagy `None`, a rendszer dönt.

### Orthogonális protokollok és fájlvezérlők

`TcpDriver` a `NetDriver` fölé bytefolyam-műveleteket nyújt.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: nem regisztrált kezeletet és a társ címét adja vissza; a kezeletet később a `sock_adopt` veszi át.
- `tcp_connect` / `tcp_connect_with`: az utóbbi a kézfogásba beágyazhatja az első payload-szakaszt, ha a backend nem tudja, a kapcsolat létrejötte után küldi.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: az utolsó a készletből közvetlenül `ManagedBuf`-ot ad vissza, már nem byte-számot.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy nem érhető esetén normál küldésre esik vissza; visszatéríti a kernelnek átadott byte-ok számát, nem garantálja a nem duplikálást.
- `tcp_shutdown`: a `Shutdown` szerint féloldali vagy teljes lezárás.

`AsDriverSock<D>` a szocket-csomagból kitárja a vezérlőt és a kezeletet: `driver` `&Rc<D>`-t, `driver_sock` `&D::Sock`-ot ad vissza.

`KtlsKey` a kernel TLS offload kulcsanyagát tárolja: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` és `seq`; `key_slice` / `iv_slice` csak a valid byte-eket adja vissza; a `Debug` elrejteti a kulcsot; a destruktor volatile írással nulláz. `KtlsVersion`: `Tls12` / `Tls13`, `KtlsCipher`: `Aes128Gcm` / `Aes256Gcm`

`AsKtlsFd` opcionális offloadot biztosít: alapértelmezésben `ktls_raw_fd` `None`-t, `install_ktls` nem támogatottat ad vissza; `&T` és `&mut T` automatikusan forwardelik.

`UdpDriver` aszinkron és nemblokkoló útvonalat egyaránt biztosít.

- `udp_bind` / `udp_connect` / `udp_local_addr`; összeköttetés után olcsóbb connected datagram hívások érhetők el.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: a backend elfogadhatja, de ignorálhatja; `gso_max_seg` a szakaszonkénti payload byte-száma, 1 = nem elérhető.
- `udp_recv_from` / `udp_send_to`: egyetlen datagram.
- `udp_recv_batch` / `udp_send_batch`: datagram-számot ad vissza, nem byte-számot.
- `udp_send_gso`: `seg_size` szerint folytonos szakaszokra vágja; a teljes payload byte-számát adja vissza, nem a szakaszok számát.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: egyetlen próbálkozást végez, csak `WouldBlock` vagy `EAGAIN` esetén ad vissza `None`-t.

`UdsDriver` útvonallal (path) unifikálja a helyi streameket.

- `uds_bind`: létrehoz és megköt egy figyelő kezeltet, amelyet közvetlenül a vezérlő birtokol.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: az üzenetekkel együtt atomikusan küldi és fogadja a natív fogantyúk listáját.

A `WatchDriver` és a `MountWatchDriver` a rendszerfigyelést és a kötésváltozásokat egyetlen közös eseményciklusba integrálja.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` és `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` és `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

A `ProcSpawnDriver` és a `TtyDriver` platformfüggetlen folyamatkeverési és terminálmódbeli szerződést biztosít, ahol a `ProcSignal` az `Interrupt`, `Terminate`, `Kill`, `Suspend` és `Resume` jelket fogja magában.

`FsDriver` az `IoDriver` fölé fájl- és könyvtárműveleteket nyújt.

- `direct_supported`: alapértelmezésben `false`; igaz esetén a hívó próbálkozik az `OpenOpt::direct`-tel.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: lezárja és elfogyasztja a kezeletet; lezárás utáni használat fordítási hiba.
- `file_drop`：szinkron destruktálási szerződés, alapértelmezetten közvetlenül eldobja a kezelőt. A `File` destruktálása ezen keresztül nulla allokalációval szabadítja fel a hívó szálban, a `file_close`-tal kettős útvonalat alkot; a backend felülírhatja, hogy szinkron módon adja vissza a leírókat és a zárolási állapotot.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` a megnyitási opciókat írja le: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` és `mode`; alapértelmezésben nincs jogkérés, `mode` alapértelmezése `0o666`. Ha a backend nem tudja biztosítani a `direct`-et, a megnyitás hibával tér vissza, nem csendes bufferelés történik; `no_cache` ignorálható.

`SyncMode`: `Data`, `Barrier` és `Full`; az utóbbi a legerősebb, gyengébb eszköz esetén a lehetséges legerősebb flush-ot hajtja végre és siklört jelez. `Advise`: `DontNeed`, `Sequential` és `Random`.

`FileStat` tartalmazza a `size`, `is_file`, `is_dir` és `mtime_ns` mezőket; a módosítási idő előjeles nanoszekundumban van megadva, és a kor előtt is lehet. `DirEntry` tartalmazza a `name`, `is_file` és `is_dir` mezőket; `name_str` nem UTF-8 név esetén `None`-t ad vissza.

`AsDriverFile<D>` kitárja a `driver` és `driver_file` tagokat. `SendFileDriver` egyszerre `TcpDriver`-t és `FsDriver`-t kér; a `send_file_raw` fájlintervallumot küld a stream-kezeltre, visszatéríti az átvitt byte-számot.

### Stream traitek és ütemezési hurokok

A stream traitek csak kölcsönzött tulajdont használnak; a visszatérő future-ek nem tartalmazzák a `Send`-korlátot, a `use<..>` pontosan elkapja a kölcsönzéseket, így a csomagolási típusok `.await`-on át is tarthatják a `&mut`-ot.

`AsyncReadRent` soros olvasást végez saját pufferbe.

- `read`: siker esetén `Ok(n)`, ahol `n` a `0..=buf_cap()` intervallumba esik; a puffernek ez az `n` byte a inicializált prefixe; `Ok(0)` beolvasási végződést vagy nullát adó kapacitást jel.
- `read_vec`: elemeken át sorrendben ír; ekvivalens egy `read`-tal az összefűzött pufferen.
- `&mut T` automatikus forwardelése.

`AsyncWriteRent` soros írást végez saját pufferből.

- `write`: egy hívás legfeljebb egy beküldést jelent; rövidítés (short write) normális; `Ok(0)` üres puffert vagy nem fogadó végpontot jel.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` automatikus forwardelése.

`AsyncReadAtRent` `&self`-gel olvashat megadott eltolásban, nem lépteti elő a fájlkurzort; `&T` és `&mut T` is forwardeli.

`AsyncWriteAtRent` `&mut self`-gel ír megadott eltolásban, kizárólagos hozzáféréssel a keveredés elkerülése érdekében; `&mut T` forwardeli.

`AsyncReadManaged` csakolvasó ablakot kölcsönöz, elkerülve a byte-onkénti másolást.

- `fill_buf`: azonnal olvasható ablakot ad vissza; üres ablak beolvasási végződést jel, a kölcsönzés alatt a stream nem mozgatható.
- `consume`: az előző ablak elejéből `amt` byte-ot von ki; nem haladhatja meg az ablak hosszát, az implementáció vágást vagy panikot hajthat végre.
- `&mut T` automatikus forwardelése.

`LocalSpawn` a tulajdonos magon sorba állít egy dobozos feladatot; a feladat nem `Send`, elkaphat `Rc`-t, `RefCell`-t és más egy szálas állapotot; `&T` és `Rc<T>` forwardeli.

`Clock` a tulajdonos magról olvas monoton nanoszekundumot; a nullpont tetszőleges, csak ugyanarra az órra vonatkozó értékekkel hasonlítható össze; `&T` és `Rc<T>` forwardeli.

`ReclaimHook` a ciklus alacsony frekvenciájú inaktivus felvételét iratja be; az `on_reclaim` `now_ns`-t kap, a hook pedig meghatározza, mennyi állapotot szabadít fel; a módszer `&self`-et vesz, közvetlenül `Rc<dyn ReclaimHook>`-ként regisztrálható; `&T` és `Rc<T>` forwardeli.

### Hibák és eredmények

`BufResult<T, B>` egy `(io::Result<T>, B)`; hiba esetén is visszaküldi a puffert, közvetlenül `let (res, buf)` dekonstruálható.

`TraitError` lefedi az `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` és `InvalidArg` változatokat; átalakítható `io::Error`-ré: `Io` változtatás nélkül áthelyezik, a többi változat rendre `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` és `InvalidInput`-ra képez.

`assert_size!` fordítási idejű byte-méret-igazítás: `assert_size!(T, 64)` pontosan 64-et igényel, `assert_size!(T <= 24)` csak 24 föléti méretet tilt.

`assert_align!` fordítási idejű igazítási igazítás: `assert_align!(T, 64)` pontosan 64 byte-os igazítást követel.
