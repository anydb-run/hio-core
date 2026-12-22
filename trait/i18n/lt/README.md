[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio vykdomojo laiko grynosos sutarties sluoksnis, apimantis buferių perėmimą, sklaidos ir surinkimo, duomenų partijų apdorojimą, įrangos topologiją, tarpbranduolinį pabudimą, bei platformų, protokolų ir failų variklių sąsajas.

Baigtinio sisteminio skambučio vykdymo metu buferį vis dar reikia turėti, todėl `IoBuf` dalina buferį į savininko žetoną ir branduoliui reikalingus adresą bei ilgį; po skambučio grįžimo žetonas atkuria buferį.

Tokios pačios topologijos žetonai tiesiogiai rašo į originalų duobės buferį; skaidymas ir atkūrimas nekursto papildomų alokacijų; skirtingos topologijos žetonams naudojamas atskiras žetonų lentelė, o išvyniojant atkuriami jau išskaidyti elementai.

## Pagrindinės savybės

- Jokių išorinių priklausomybių: tik standartinė biblioteka, klaidos ir diagnostika parašytos rankiniu būdu, skaidriai perduodamos aukštesniems sluoksniams.
- Vienam buferiui nulis papildomų alokacijų: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` ir custom fiksuoto ilgio rėmų skaidymas perkelia tik savininkystę.
- Konteinerių modifikavimas vietoje: `Vec<B>` ir `Box<[B]>` esant toms pačioms žetono ir elemento topologijoms tiesiogiai rašo į originalų duobės buferį, skirtingos topologijos atveju išskiriami atskira žetonų lentelė; panikos išvyniojimas skaidymo metu atkuria jau sukurtus žetonus, elementai neišteka.
- Nulis platformų šakų: niekur nėra platformos sąlyginio kompiliavimo; aptikimas, branduolių prisiškelimas ir pabudimas įgyvendinami kiekvieno sistemos galinės dalies.
- Vienkelis eksportas: visi vieši tipai importuojami tiesiai iš crate šaknies, pvz., `hio_trait::UdpBatch`.
- Kompiliavimo laikotarpiu topologijos aserčiai: `assert_size!` ir `assert_align!` naudojami kritinių struktūrų baitų dydžiui ir lygiavimui fiksuoti.

## Naudojimas ir sąsaja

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

Pilnas demonstravimas: [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Sąsaja

Buferių, sklaidos-surinkimo ir partijų apdorojimo savybės yra `unsafe`: įgyvendintojas privalo užtikrinti, kad adresas išliktų stabilus skolinimo laikotarpiu, ir kad žetonas pilnai laiko alokacijos savininkystę.

### Buferių perėmimas

`IoBuf` tik skaitymo buferis.

- `as_init`: suinicializuotas priekis.
- `buf_ptr` / `buf_len` / `is_empty`: priekio adresas, ilgis ir tuštumo patikra.
- `into_raw`: išskaido į savininko žetoną, adresą ir ilgį.
- `from_raw`: atkuria buferį iš žetono, priima žetonus iš abiejų skaidymo kelių (skaitymo ir rašymo).

`IoBufMut` rašomasis buferis, paveldi `IoBuf` ir `SetLen`.

- `as_uninit`: viso talpos nesubūrintas vaizdas.
- `buf_mut_ptr` / `buf_cap`: rašomas adresas ir bendra talpa.
- `into_raw_mut`: išskaido į žetoną, rašomą adresą ir visą talpą.

`SetLen` keičia matomą suinicializuotą ilgį.

- `set_len`: naujas ilgis negali viršyti talpos, po juo esantys baitai turi būti suinicializuoti; buferis be liekanos talpos išlieka visiškai matomas.

`IoBuf` įgyvendinta `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` ir `&'static str`; `IoBufMut` ir `SetLen` tik pirmiesiems trims.

### Sklaida ir surinkimas

`IoSliceRaw` ir `IoSliceMutRaw` yra atitinkamų `iovec` `#[repr(C)]` įrašai, kiekvienas teikia tuščio įrašo konstantą `EMPTY`; `WSABUF` topologija skiriasi, reikalingas lauko lauko konversija.

`IoVecBuf` tik skaitymo buferių vektorius.

- `vec_len` / `total_len`: elementų skaičius ir suinicializuotų ilgų suma.
- `into_raw_vec`: įrašo `min(vec_len, dst_li.len())` įrašų, grąžina įrašytų skaičių.
- `from_raw`: atkuria konteinerį iš žetonų.

`IoVecBufMut` rašomas buferių vektorius.

- `vec_len` / `total_cap`: elementų skaičius ir talpų suma.
- `into_raw_mut_vec`: įrašo `min(vec_len, dst_li.len())` rašomų įrašų.
- `from_raw`: atkuria konteinerį iš žetonų.
- `set_vec_len`: išdalija bendrą ilgį pagal tvarką, vėlesnius elementus prilygina nuliui.

`[B; N]` žetoną deda ant duobės; `Vec<B>` ir `Box<[B]>` esant toms pačioms žetono ir elemento topologijoms modifikuoja vietoje, skirtingos topologijos atveju sukuriamas atskiras žetonų lentelė.

### Duomenų partijų apdorojimas

`UdpBatch` duomenų gramdų partija, siunčiama per vieną skambutį.

- `batch_len` / `batch_cap`: dabartinis gramdų skaičius ir didžiausias lizdų skaičius.
- `into_raw_batch`: vienu metu įrašo apkrovos įrašus ir tikslinius adresus, įrašomų skaičius yra `batch_len`, apkrovos lentelės ir adresų lentelės mažiausias iš trijų.
- `from_raw_batch`: atkuria partiją iš žetonų.

`UdpBatchMut` duomenų gramdų partija, gaunama per vieną skambutį.

- `batch_len` / `batch_cap`: lizdų skaičius ir didžiausias lizdų skaičius.
- `into_raw_mut_batch`: įrašo rašomas apkrovos įrašus.
- `from_raw_mut_batch`: atkuria partiją iš žetonų.
- `set_batch_len`: pagal tvarką taiko metaduomenis, nepraneštus galinius lizdus prilygina nuliui, `batch_len` nekeičia.

`UdpPktMeta` vienos gramdos užbaigimo metaduomenys.

- `addr`: šaltinio adresas gaunant arba tikslinis adresas siunčiant.
- `len`: apkrovos ilgis.
- `gso_seg`: gavimo šanso perkėlimo praneštas segmentų baitų dydis, ne segmentų skaičius.
- `ecn`: gramdos eksplizityvios prieplūties pranešimo bitas.

### Įrangos topologija ir branduolių prisiškelimas

`Topology` apibūdina procesui prieinamus loginius branduolius ir pagal išdėstymo strategiją parenka prisiškelimo tikslus.

- `probe`: atpažįsta vietinę topologiją.
- `allowed_cpu_li`: procesui paleidžiamų branduolių poaibis, atspindintis konteinerio `cpuset` ir `taskset` apribojimus.
- `select_core_li`: pagal `Placement` parenka iki `cnt` branduolių; kai `cnt` lygus 0 arba prieinama rinktis tuščia, grąžinama tuščia lentelė.
- `pin_current` / `pin_verify`: prisiškelia dabartinį gautį prie nurodyto branduolio ir patikrina atgaliniu skaitymu.

`Placement` pagal nutyrimą `PerfCoreFirst`: pirmiausia ima visus našumo branduolių pagrindinius gautis, tada efektyvumo branduolių pagrindinius gautis, galiausiai papildo abiejų tipų branduolių SMT brolius; `Auto` pirmiausia užpildo fizinius branduolius, tada naudoja brolių branduolius, neskieičia didelių ir mažų; `PinList` išlaiko kviečiančiojo tvarką, išmeta numerius, esančius prieinama rinktis išorėje, dubliuotus numerius palieka tik pirmąjį pasikartojimą.

`CpuInfo` fiksuoja `id`, `kind` (`Perf` / `Eff`), `numa` ir `smt_group`; to paties fizinio branduolio gautys dalinasi `smt_group`. `CoreId` ir `NumaId` yra atitinkami identifikavimo tipai.

### Tarpbrandulinis pabudimas ir demontavimo talonai

Kiekvienas branduolys išimtinai valdo savo `!Send` užduočių būseną; kito branduolio ir išoriniai gautys jos negali išleisti. `DropTicket` tik grąžina rodmenį ir jo išleidimo funkciją kuriančiam branduoliui, ją atlieka to branduolio gautis.

- `RemoteWake`: `wake` nutraukia tikslinio branduolio įvykių ciklą; `wake_from_core` pagal nutyrimą perduoda į `wake`, galinė dalis gali specializuotis tiesioginio perdavimo keliu.
- `DropReturn::send_ticket`: gamintojas grąžina taloną tiksliniam branduoliui; nepavykimo atveiu taloną ima atgal, gali pabandyti dar kartą arba palikti, kol savininko branduolis tampa pasiekiamas.
- `WakeSink`: tikslinio branduolio pusės talonų eilė; `drop_return` imasi gamintojo rankenėlę, `drain_ticket_li` atlieka po vieną ir grąžina skaičių, `has_pending` pagrindiniam ciklui nustatyti, ar reikia išleisti; antras funkcijos žingsnis privalo atlikti arba laikyti taloną, metimas reiškia jo saugomos alokacijos nutekėjimą.
- `DropTicket`: nesaugus `new`, supakuojantis rodmenį ir išleidimo funkciją; `exec_on_owner` atliekamas savininko branduolyje; nėra nei `Copy`, nei `Drop`, tas pats talonas negali būti atliktas du kartus, metimas yra eksplicitus nutekėjimas, ne beprotiškas išleidimas klaidingoje gautyje.

### Platforma ir bendras tinklas

`Platform` parenka vieną galinę dalį, susieja `Topo`, `Wake` ir `Driver`.

- `probe_topo`: atpažįsta įrangos topologiją.
- `new_driver`: pagal `DriverCfg` sukuria įvykių ciklo variklį ir pabudimo rankenėlę; variklis grąžinamas kaip `Rc` ir lieka jį sukūrusiame gautyje.

`IoDriver` valdomas vieno branduolio gautis.

- `flush_submit`: pateikia eilėje stovinčias operacijas, grąžina į branduolį perduotų skaičių; kiek kiekviena rate pateikti, lemia `submit_all`.
- `submit_wait`: pirmiausia pateikia, tada laukia užbaigimo; `None` laukia užbaigimo, pabudimo ar signalo, `Some` apribos laukimo trukmę.
- `reclaim_idle`: laisvalaiko atkūrimo kabliukas, apie kartą per sekundę, pagal nutyrimą tuščias įgyvendinimas.
- `local_wake`: gauna šio ciklo pabudimo rankenėlę.

`DriverCfg` apibūdina žiedo talpas, universalus visoms galinėms dalims.

- Pagal nutyrimą `sq_cap` yra 256, `cq_mult` yra 2, `fixed_fd_cap` yra 0, `submit_all` yra `true`.
- `cq_mult` yra užbaigimo eilės dauginamasis palyginti su pateikimo eile; didesnis 1, gali absorbuoti užbaigimus, pasiekiančius ciklui būnant užimtam.
- Kai `fixed_fd_cap` lygus 0, išjungiamas identifikatorių fiksuotas registravimas; galinė dalis grįžta į operaciją po operacijos identifikatorių pateikimą.
- Kai `submit_all` tiesa, kiekviena rate pateikiamos visos eilėje stovinčios operacijos, priešingais atvejais pateikiama partėmis.

`NetDriver` ant `IoDriver` tik susitaria dėl rankenėlių ir buferių baseino.

- Susieti tipai: per gautis judamas `UnboundSock`, variklio laikomi `Sock` ir `BufPool`, iš baseino paimtas `ManagedBuf`.
- `sock_open` / `sock_adopt`: pirmasis variklio gautyje atidaro ir konfigūruoja neregistruotą rankenėlę, grąžintas `UnboundSock` gali būti perkeltas tarp gautų; antrasis tikslinio branduolio gautyje perima, kiekviena rankenėlė perimama tik kartą.
- `sock_from_std_tcp` / `sock_from_std_udp`: perima prijungtas arba prisegtas standartinės bibliotekos rankenėles, neatidaro identifikatorių iš naujo.
- `buf_pool_new`: sukuria `buf_cap` vienetų `buf_len` baitų buferių baseiną.
- `sock_close`: uždaro rankenėlę, užbaigiama, kai branduolis išleidžia identifikatorių.
- `sock_drop`: sinchroninis naikinimo kontraktas, numatyta tiesiogiai numesti rankenėlę. Aukštesnio sluoksnio naikinimas per jį atlieka nulio priskyrimo atleidimą skambintojo gijoje, neįtraukia užduočių į eilę ir nereikalauja, kad įvykių ciklas veiktų; galinė dalis gali persidefinuoti, kad iškart grąžintų registrą ar paruoštą lizdą.

`Domain` yra `V4` / `V6`, `from_addr` pagal adresą nustato šeimą. `SockType` yra `Stream` / `Dgram`. `SockCfg` apibūdina atidarymo parinktis: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` ir `v6_only`; pagal nutyrimą visos išjungtos arba `None`, sprendžia sistema.

### Ortogonalūs protokoliai ir failų varikliai

`TcpDriver` ant `NetDriver` teikia baitų srauto operacijas.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: grąžina neregistruotą rankenėlę ir priešingos pusės adresą, rankenėlę vėliau perima `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: antrasis rankšaukos metu gali nešti pirmojo segmento apkrovą; nesugebantis nešti galinė dalis siunčia po prijungimo.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: paskutinis tiesiai iš baseino grąžina `ManagedBuf`, nebeatsakro baitų skaičiaus.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: nulinio kopijavimo neprieinamumo atveiu pereina prie įprasto siuntimo, grąžina į branduolį perduotų baitų skaičių, neįsako, kad neiškartuota.
- `tcp_shutdown`: pagal `Shutdown` dalinis arba pilnas uždarymas.

`AsDriverSock<D>` iš seklio apvalkalo atveria variklį ir rankenėlę: `driver` grąžina `&Rc<D>`, `driver_sock` grąžina `&D::Sock`.

`KtlsKey` saugo branduolio TLS perkėlimo rakto medžiagą: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` ir `seq`; `key_slice` / `iv_slice` grąžina tik galiojančius bajtus; `Debug` slepia raktus; demontavimas per `volatile` rašymą išvalo. `KtlsVersion` yra `Tls12` / `Tls13`, `KtlsCipher` yra `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` teikia opcioninį perkėlimą: pagal nutyrimą `ktls_raw_fd` grąžina `None`, `install_ktls` grąžina nepalaiko; `&T` ir `&mut T` automatiškai perduodami.

`UdpDriver` vienu metu teikia asinchroninį ir neblokavimo kelius.

- `udp_bind` / `udp_connect` / `udp_local_addr`; prijungus galima naudoti pigesnius prijungtas gramdas.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: galinė dalis gali priimti ir ignoruoti; `gso_max_seg` yra kiekvieno segmento apkrovos baitų skaičius, 1 reiškia, kad neprieinama.
- `udp_recv_from` / `udp_send_to`: viena grinda.
- `udp_recv_batch` / `udp_send_batch`: grąžina gramdų skaičių, ne baitų skaičių.
- `udp_send_gso`: pagal `seg_size` padalija į nuoseglius segmentus, grąžina bendrą apkrovos baitų skaičių, ne segmentų skaičių.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: bando tik kartą, tik `WouldBlock` arba `EAGAIN` atveiu grąžina `None`.

`UdsDriver` per kelius unifikuoja vietinius srautus.

- `uds_bind`: sukuria ir prisega stebėtojo rankenėlę, tiesiogiai saugomą variklio.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：atominis natyvinių rankčių sąrašo siuntimas ir priėmimas kartu su pranešimais。

`WatchDriver` ir `MountWatchDriver` integruoja sistemos stebėjimą ir tomų montavimo pokyčius į vieną įvykių ciklą。

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`、`proc_wait_exit` ir `raw_fd_wait`。
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` ir `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）。

`ProcSpawnDriver` ir `TtyDriver` suteikia tarpplatforminį proceso paleidimo ir terminalo režimo sutarčių rinkinį，kur `ProcSignal` apima `Interrupt`、`Terminate`、`Kill`、`Suspend` ir `Resume`。

`FsDriver` ant `IoDriver` teikia failų ir katalogų operacijas.

- `direct_supported`: pagal nutyrimą `false`; tiesa atveiu kviečiantysis bando `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: suvartoja rankenėlę; naudojimas po uždarymo yra kompiliavimo klaida.
- `file_drop`: sinchroninis naikinimo kontraktas, numatyta tiesiogiai numesti rankenėlę. `File` naikinant per jį atliekamas nulio priskyrimo atleidimas skambintojo gijoje, su `file_close` sudarant dvigubą taką; galinė dalis gali persidefinuoti, kad sinchroniškai grąžintų deskriptorių ir rakto būseną.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` apibūdina atidarymo parinktis: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` ir `mode`; pagal nutyrimą jokių teisių nepareiškia, `mode` pagal nutyrimą `0o666`. Galinė dalis negalinti patenkinti `direct` atveiu atidarymas nepavyksta, beprotiškai nebuferiuojama; `no_cache` gali būti ignoruojamas.

`SyncMode` yra `Data`, `Barrier` ir `Full`; paskutinis stipriausias, esant silpnesnei įrenginei atliekamas stipriausias pasiekiamas atnaujinimas ir pranešama sėkmė. `Advise` yra `DontNeed`, `Sequential` ir `Random`.

`FileStat` turi `size`, `is_file`, `is_dir` ir `mtime_ns`; modifikavimo laikas yra ženklini nanosekundai, gali būti ankstesnis nei epochos pradžia. `DirEntry` turi `name`, `is_file` ir `is_dir`; `name_str` grąžina `None`, kai pavadinimas nėra UTF-8.

`AsDriverFile<D>` atveria `driver` ir `driver_file`. `SendFileDriver` vienu metu reikalauja `TcpDriver` ir `FsDriver`; `send_file_raw` perduoda failo intervalą į srauto rankenėlę, grąžina perduotų baitų skaičių.

### Srauto savybės ir planavimo kabliukai

Srauto savybės tik paskolauja savininkystę; grąžinami future neturi `Send` apribojimo, `use<..>` tiksliai užfiksuoja skolinimus, todėl apvalkalų tipai gali per `.await` laikyti `&mut`.

`AsyncReadRent` sekuosiai skaityja į savo buferį.

- `read`: sėkmės atveiu `Ok(n)` patenka į `0..=buf_cap()`, buferis šiuos `n` bajtus turi suinicializuotu prikiu; `Ok(0)` reiškia, kad įvestis baigta arba talpa nepateikta.
- `read_vec`: tarp elementų sekuosiai rašo, ekvivalentu vienam `read` atlikimui sujungtam buferiui.
- `&mut T` automatiškai perduodamas.

`AsyncWriteRent` sekuosiai rašo iš savo buferio.

- `write`: viename skambutyje daugiausia vienas pateikimas, trumpas skaičius yra normalus; `Ok(0)` reiškia tuščią buferį arba gavėjas nebeatima.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` automatiškai perduodamas.

`AsyncReadAtRent` su `&self` skaito per poslinkį, nejudina failo žymeklio; `&T` ir `&mut T` abu perduodami.

`AsyncWriteAtRent` su `&mut self` rašo per poslinkį, išskirtas, kad išvengia susikirtimo; `&mut T` perduodamas.

`AsyncReadManaged` paskolauja tik skaitymo langą, kad išvengtų baitas po bajto kopijavimo.

- `fill_buf`: grąžina iškart skaitytiną langą; tuščias langas reiškia, kad įvestis baigta; skolinimo laikotarpiu srautas nebegali būti keičiamas.
- `consume`: nuo ankstesnio lango pradžios iškėlia `amt` baitų; negali viršyti to lango ilgio, įgyvendinimas gali apkirpti arba panikuoti.
- `&mut T` automatiškai perduodamas.

`LocalSpawn` savo branduolyje į eilę išdeda supakuotą užduotį; užduotis neturi `Send`, gali sugauti vienagautės būsenas, pvz., `Rc` ir `RefCell`; `&T` ir `Rc<T>` perduodami.

`Clock` savo branduolyje skaito monotoninius nanosekundes; reikšmės pradžia laisva, lyginama tik su to paties laikrodžio rodmenimis; `&T` ir `Rc<T>` perduodami.

`ReclaimHook` prenumeruoja ciklo žemo dažnio laisvalaiko atkūrimą; `on_reclaim` gauna `now_ns`, o kabliukas nusprendžia, kiek būsenos išleisti; metodas ima `&self`, gali būti registruojamas tiesiai kaip `Rc<dyn ReclaimHook>`; `&T` ir `Rc<T>` perduodami.

### Klaidos ir rezultatai

`BufResult<T, B>` yra `(io::Result<T>, B)`; net ir pralaimėjus buferis grąžinamas kartu, galima tiesiogiai dekonstruoti `let (res, buf)`.

`TraitError` apima `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` ir `InvalidArg`; galima konvertuoti į `io::Error`: `Io` perduodamas nepakeistas, kiti variantai atitinkamai atvaizduojami į `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` ir `InvalidInput`.

`assert_size!` kompiliavimo metu fiksuoja baitų dydį: `assert_size!(T, 64)` tiksliai lygus 64, `assert_size!(T <= 24)` tik draudžia viršyti 24.

`assert_align!` kompiliavimo metu fiksuoja lygiavimą: `assert_align!(T, 64)` reikalauja, kad lygiavimas būtų lygiai 64 baitų.
