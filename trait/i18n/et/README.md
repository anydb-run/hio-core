[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio rakenduskorra puhas kokkuleppekiht, mis hõlmab puhvri üleandmist, hajutamist ja kogumist, andmeeride töötlemist, riistvara topoloogiat, tuumadevahelist ärkämist ning platvormi-, protokollide- ja failidraiverite liidesi.

Lõpetava süsteekutse käigus tuleb puhver siiski pidamas hoida, mistõttu `IoBuf` jagab puhvri omaniku lippu ja tuule jaoks vajaliku aadressi ning pikkuseks, ning kutse naasmisel taastatakse puhver lipu abil.

Sama paigutusega lipud kirjutavad otse algsele heap-puhvri, jaotamine ja taastamine ei tekita täiendavaid eraldusi; kui lipu paigutus erineb, kasutatakse iseseisvat liputabelit ja laiendamisel taastatakse jaga jooksul tekkinud elemendid.

## Põhilised omadused

- Null väliseid sõltuvusi: ainult standardraamatukogu, vead ja diagnostika käsitsi kirjutatud, ülemisele kihile läbipaistvalt edasi saadetud.
- Ühe puhvri puhul null täiendavaid eraldusi: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` ja kohandatud fikse pikkusega raamide jaotamine edastab ainult omavahetuse.
- Konteinerite paigal kirjutamine: `Vec<B>` ja `Box<[B]>` kirjutavad lipu ja elemendi paigutus samaks olles otse algsele heap-puhvri, erineva paigutuse korral eraldatavat iseseisvat liputabelit; jaotamisel poolel paanikakäitumisel taastatakse juba tekkinud lipid, elemendid ei lekita.
- Null platvormiharudeid: ei esine ühtegi platvormist tingimusega kompili; tuvastamine, tuumade seotamine ja ärkamine on realiseeritud igal süsteemtagaküljel.
- Ühekordne eksporti teekond: kõik avalikud tüübid imporditakse otse crate juurest, näiteks `hio_trait::UdpBatch`.
- Kordistajaajal paigutuse assertide: `assert_size!` ja `assert_align!` kinnitavad oluliste struktuuride bajetisuuruse ja joonduse.

## Kasutamine ja liidesed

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

Täisnäidis on vaata [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Liidesed

Puhvrite, hajutamise-kogumise ja eride treidad on kõik `unsafe`: implementeerija peab tagama, et aadressid on laenu perioodi vältel stabiilsed ning lipud hoiavad täielikku eralduse omavahetust.

### Puhvri üleandmine

`IoBuf` lugemispuhver.

- `as_init`: inicialiseeritud eelmärgi.
- `buf_ptr` / `buf_len` / `is_empty`: eelmärgi aadress, pikkus ja tühjuse kontroll.
- `into_raw`: jagamine omaniku lippu, aadressi ja pikkuseks.
- `from_raw`: puhvri taastamine lipust, aktsepteerib nii lugemise- kui kirjutamisteed tekkivaid lippe.

`IoBufMut` kirjutuspühver, pärandab `IoBuf` ja `SetLen`.

- `as_uninit`: täisvõimega mitteinicialiseeritud vaade.
- `buf_mut_ptr` / `buf_cap`: kirjutatav aadress ja koguvõimekus.
- `into_raw_mut`: jagamine lippu, kirjutatavaks aadressiks ja täisvõimekuseks.

`SetLen` reguleerib nähtava inicialiseeritud pikkuse.

- `set_len`: uus pikkus ei tohi ületada võimekust, all asuvad bajetid peavad olema inicialiseeritud; puhver ilma järelejäänud võimekusega hoiab täisaust nähtavana.

`IoBuf` on implementeeritud `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` ja `&'static str` jaoks; `IoBufMut` ja `SetLen` ainult esimese kolme jaoks.

### Hajutamine ja kogumine

`IoSliceRaw` ja `IoSliceMutRaw` on vastavate `iovec` `#[repr(C)]` tabeli elemendid, igaüks pakub tühja elemendi konstanti `EMPTY`; `WSABUF` paigutus on erinev, vajadus väljavalduvalt teisendada.

`IoVecBuf` lugemispuhvri vektor.

- `vec_len` / `total_len`: elementide arv ja inicialiseeritud pikkuste summa.
- `into_raw_vec`: kirjutab `min(vec_len, dst_li.len())` tabeli elementi, tagastab kirjutatud arvu.
- `from_raw`: konteineri taastamine lipust.

`IoVecBufMut` kirjutuspühvri vektor.

- `vec_len` / `total_cap`: elementide arv ja võimekuste summa.
- `into_raw_mut_vec`: kirjutab `min(vec_len, dst_li.len())` kirjutatavat tabeli elementi.
- `from_raw`: konteineri taastamine lipust.
- `set_vec_len`: jaotab kogu pikkuse järjekorras, järgnevad elemendid pannakse nulli.

`[B; N]` paigutab lipu põnde; `Vec<B>` ja `Box<[B]>` kirjutavad lipu ja elemendi paigutus samaks olles paigal, erineva paigutuse korral loo eraldi liputabeli.

### Andmeeride töötlemine

`UdpBatch` ühe kutse saadetavad andmepakid.

- `batch_len` / `batch_cap`: praegused andmepakid arv ja maksimaalne pesade arv.
- `into_raw_batch`: kirjutab samaaegselt koormuse tabeli elemendid ja siht-aadressid, kirjutatud arv on `batch_len`, koormustabeli ja aadressitabeli kolme väärtuse miinimum.
- `from_raw_batch`: eride taastamine lipust.

`UdpBatchMut` ühe kutse vastuvõetavad andmepakid.

- `batch_len` / `batch_cap`: pesade arv ja maksimaalne pesade arv.
- `into_raw_mut_batch`: kirjutab kirjutatavad koormuse tabeli elemendid.
- `from_raw_mut_batch`: eride taastamine lipust.
- `set_batch_len`: rakendab metaandmed järjekorras, aruandeta jätmel pesad pannakse nulli, `batch_len` ei muutu.

`UdpPktMeta` ühe andmepaki meandisandad.

- `addr`: vastuvõtmisel allikaaadress või saatmisel siht-aadress.
- `len`: koormuse pikkus.
- `gso_seg`: vastuvõtukülje offload aruandes sektsiooni bajetisuurus, mitte sektsioonide arv.
- `ecn`: andmepaki ekspliitsi kongestiooni teavitusbiti。

### Riistvara topoloogia ja tuumade seotamine

`Topology` kirjeldab protsessile saadaval olevaid loogilisi tuumad ja valib paigutusstrateegiaga tuumade seotamise sihtmärgid。

- `probe`: sellele masinale topoloogia tuvastamine。
- `allowed_cpu_li`: protsessile käivatavate tuumade alamhulk, kajastab juba konteineri `cpuset` ja `taskset` piiranguid。
- `select_core_li`: valib `Placement` järgi kuni `cnt` tuuma; kui `cnt` on 0 või saadaval hulk on tühi, tagastab tühja tabeli。
- `pin_current` / `pin_verify`: seob praeguse lõu endamärgitud tuumaga ja lugedes tagasi kontrollib。

`Placement` vaikimisi `PerfCoreFirst`: võtad kõigepealt kõik jõudlustuumade pealised lõu, seejärel efektiivsustuumade pealised lõu, lõpuks täiendad mõlema tüübi tuumade ülekogumise venna-lõu; `Auto` täidab esmalt füüsikalised tuumad ja seejärel kasutab venna-tuuma, ei erista suuri ega väikeseid tuume; `PinList` hoiab kutsevaajaja järjekorra, heitab saadaval hulga väljal olevad numbrid, korduvad numbrid jäetakse esimesele esinemisele。

`CpuInfo` salvestab `id`, `kind` (`Perf` / `Eff`), `numa` ja `smt_group`; sama füüsilise tuuma lõu jagavad `smt_group`. `CoreId` ja `NumaId` on vastavate identifitseerimistüübid。

### Tuumadevaheline ärkamine ja destruktori piletid

Iga tuum omab eranditult oma `!Send` ülesandeseisundit, teiste tuumade ja välis-lõu ei tohi seda vabastada. `DropTicket` saadab ainult näidaja ja selle vabastamisfunktsiooni tagasi loomistuumale, kust see tuuma lõu käivitab.

- `RemoteWake`: `wake` katkestab sihttuuma sündmustsüklit; `wake_from_core` edastab vaikimisi `wake`-le, tagakülg võib spetsialiseerida otse saadetud teele。
- `DropReturn::send_ticket`: tootja viskab pileti tagasi sihttuumale; nurjumisel võetakse pilet tagasi, võimalik on kordada või ootada, kuni omaniku tuum on saadaval, enne vabastamist。
- `WakeSink`: sihttuuma külje piletijada, `drop_return` hõivab tootja käepidemera, `drain_ticket_li` käivitab pilte ükskõik millist ja tagastab arvu, `has_pending` aitab peatsüklus otsustada, kas vaja tühjendada; sulgemine peab käivitama või piletit pidama, ärahüütamine on lekkuv, mida see valvab eraldus。
- `DropTicket`: ebaselge `new` pakend näidaja ja vabastamisfunktsioon, `exec_on_owner` käivitatakse omaniku tuumal; ei `Copy` ega `Drop`, sama pileti ei saa käivitada kaks korda, ärahüütamine on selge lekkuv, mitte vaigune vabastamine vales lõpus。

### Platvorm ja ühiskasutuse võrgustik

`Platform` valib tagakülje ühe korra, seob `Topo`, `Wake` ja `Driver`-i。

- `probe_topo`: riistvara topoloogia tuvastamine。
- `new_driver`: loob `DriverCfg` järgi sündmustsükli draiveri ja ärkamiskäepidemera, draiver tagastatakse `Rc`-na ja jääb loomis-lõppu。

`IoDriver` ajab ühe tuuma lõp。

- `flush_submit`: esitab ridades olevate toimingute, tagastab tuulele antud arvu; iga raadi esitatud arvu määrab `submit_all`。
- `submit_wait`: esmalt esitamine, seejärel ootamine lõppu; `None` ootab lõppu, ärkamist või signaali, `Some` piirab ootamisaega。
- `reclaim_idle`: hääletu korduv kook, umbes kord sekundis, vaikimisi tühi implementatsioon。
- `local_wake`: hõivab selle tsükli ärkamiskäepidemera。

`DriverCfg` kirjeldab rõngavõimekust, universaalne üle tagakülgade。

- Vaikimisi `sq_cap` on 256, `cq_mult` on 2, `fixed_fd_cap` on 0, `submit_all` on `true`。
- `cq_mult` on lõpuketta suhe esitamiskettale, väärtus üle 1 imab sisse tsükli hõivatud ajal saabuvad lõpu。
- `fixed_fd_cap` väärtusega 0 lülitatakse välja kirjeldajate fikseeritud registreerimine, tagakülg naaseb toiminguti kaupa kirjeldajate esitamisele。
- `submit_all` tõelisel esitatakse iga raadi kõik ridad olevad toimingud, vastasel juhul ositi。

`NetDriver` `IoDriver`-i kohal määrab ainult käepidemed ja puhvrikogud。

- Seotud tüübid: lõu vahel teisaldatav `UnboundSock`, draiveri hoiatav `Sock` ja `BufPool`, kogust võetud `ManagedBuf`。
- `sock_open` / `sock_adopt`: esimene avab ja seab draiveri lõpus registreerimata käepidemera, tagastatud `UnboundSock` on lõu vahel teisaldatav; teine võtab sihttuuma lõpus üle, iga käepideme võetakse üle üks kord。
- `sock_from_std_tcp` / `sock_from_std_udp`: võtab üle ühendatud või seotud standardraamatukonna käepidemed, ei ava kirjeldajat uuesti。
- `buf_pool_new`: loob `buf_cap` tükist `buf_len` bajeti puhvrikogu。
- `sock_close`: suudab käepidemera ja lõpetab pärast tuule kirjeldaja vabastamist。
- `sock_drop`: Synchronne lõpetamise leping, vaikimisi käsitluse otse kaotamine. Ülemise kihi lõpetamisel vabastatakse see kaudu kutva lõimingus eraldusteta, ei panda ülesandeid järjekorda ega nõua sündmuslõike käimist; tagamaa saab selle üle kirjutada, et kohe tagasi anda registreerimistabel või valmisauk.

`Domain` on `V4` / `V6`, `from_addr` määrab perekonna aadressi järgi. `SockType` on `Stream` / `Dgram`. `SockCfg` kirjeldab avamisel valikuid: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` ja `v6_only`, vaikimisi kõik suletud või `None`, määrab süsteem。

### Ortofoota protokollid ja failidraiverid

`TcpDriver` `NetDriver`-i kohal pakub bajetivoogutoiminguid。

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`。
- `tcp_accept_unbound`: tagastab registreerimata käepidemera ja vastasmärgi aadressi, käepideme võtab hiljem üle `sock_adopt`。
- `tcp_connect` / `tcp_connect_with`: teine võib suudluses kannata esimest koormuse sektsiooni, kandmata tagakülg saadab ühenduse lõpetamisel。
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: viimane võtab kogust otse `ManagedBuf`-i, ei tagasta enam bajetide arvu。
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: nullkoopia puudumisel naaseb tavasaatmisele, tagastab tuulele antud bajetide arv, ei luba mittekopeerimist。
- `tcp_shutdown`: `Shutdown` järgi pool-suudmine või täissuudmine。

`AsDriverSock<D>` avab soketi pakendist draiveri ja käepidemera: `driver` tagastab `&Rc<D>`, `driver_sock` tagastab `&D::Sock`。

`KtlsKey` salvestab tuule TLS offload võttematerjali: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` ja `seq`; `key_slice` / `iv_slice` tagastavad ainult kehtivaid bajette; `Debug` peidab võtme; destruktor kasutab volatile kirjutamisega nullistamist. `KtlsVersion` on `Tls12` / `Tls13`, `KtlsCipher` on `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`。

`AsKtlsFd` pakub valikulisi offloadi: vaikimisi `ktls_raw_fd` tagastab `None`, `install_ktls` tagastab toeta, `&T` ja `&mut T` edastavad automaatselt。

`UdpDriver` pakub samaaegselt asünkroonse ja mittenblokeeriva kahte teed。

- `udp_bind` / `udp_connect` / `udp_local_addr`; ühenduse järel saab kasutada soodsamaid ühendatud andmepakikutseid。
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: tagakülg võib aktseptida ja ignoreerida; `gso_max_seg` on iga sektsiooni koormuse bajetiarv, 1 tähendab kasutamata。
- `udp_recv_from` / `udp_send_to`: üksik andmepak。
- `udp_recv_batch` / `udp_send_batch`: tagastab andmepakide arvu, mitte bajetide arvu。
- `udp_send_gso`: lõikab `seg_size` järgi järjest sektsioonideks, tagastab koormuse kogubajetiarvu, mitte sektsioonide arvu。
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: proovib ainult korra, tagastab `None` ainult `WouldBlock` või `EAGAIN` korral。

`UdsDriver` ühendab tee järgi kohaliku voogu。

- `uds_bind`: loob ja seob kuullemiskäepidemera, hoiab otse draiver。
- `uds_listen` / `uds_accept_unbound` / `uds_connect`。
- `uds_recv` / `uds_send` / `uds_shutdown`。
- `UdsHandlePassDriver`: Atomaalselt saadab ja vastu võtab natiivsete käepidemete loendeid sõnumidega.

`WatchDriver` ja `MountWatchDriver` liidavad süsteemijälgimise ja kettamnteerimise muutused ühte sündmustsükki

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` ja `raw_fd_wait`
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` ja `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`)

`ProcSpawnDriver` ja `TtyDriver` pakuvad platvormisõltumatut protsessi loomist ja terminalirežiimi kokkulepet, kus `ProcSignal` hõlmab `Interrupt`, `Terminate`, `Kill`, `Suspend` ja `Resume`

`FsDriver` `IoDriver`-i kohal pakub faili ja kausta toiminguid。

- `direct_supported`: vaikimisi `false`; tõelisel proovib kutsevajaja `OpenOpt::direct`。
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`。
- `file_close`: tarbib käepidemera, kasutamine pärast sulgemist on kompilitaaviga。
- `file_drop`: Synchronne lõpetamise leping, vaikimisi käsitluse otse kaotamine. `File` lõpetamisel vabastatakse see kaudu kutva lõimingus eraldusteta, moodustades koos `file_close`-ga kaksereilise mehhanismi; tagamaa saab selle üle kirjutada, et sünkroonselt tagasi anda deskriptor ja lukustuse olek.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`。

`OpenOpt` kirjeldab avamisel valikuid: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` ja `mode`, vaikimisi ei küsitata mingeid õigusi, `mode` vaikimisi `0o666`. Kui tagakülg ei suuda `direct`-i rahuldada, avamine nurjub, ei puhverdata vaikides; `no_cache` võib olla ignoreeritud。

`SyncMode` on `Data`, `Barrier` ja `Full`, viimane on tugeim; kui seade on nõrgem, käivitatakse tugeim saadaval värskendus ja aruandletakse edu. `Advise` on `DontNeed`, `Sequential` ja `Random`。

`FileStat` sisaldab `size`, `is_file`, `is_dir` ja `mtime_ns`, muutmisaeg on märkiga nanosekundis, võib olla varem kui epoch. `DirEntry` sisaldab `name`, `is_file` ja `is_dir`, `name_str` tagastab `None`, kui nimi ei ole UTF-8。

`AsDriverFile<D>` avab `driver` ja `driver_file`. `SendFileDriver` nõuab korraga `TcpDriver`-i ja `FsDriver`-i, `send_file_raw` saadab faili vahemiku voogukäepidemesse, tagastab edastatud bajetide arvu。

### Voogutreidad ja ajastuskook

Voogutreidad laenavad ainult omavahetust, tagastatud future-d ei too endaga `Send`-i piirangut, `use<..>` haarab täpselt laenu, mistõttu pakenditüüp suudab `.await`-i lõikes hoida `&mut`-i。

`AsyncReadRent` loeb järjest omale puhvri。

- `read`: õnnestunul `Ok(n)` jääb vahemikku `0..=buf_cap()`, puhver on nendest `n` bajetist inicialiseeritud eelmärgi; `Ok(0)` tähendab sisendi lõppu või võimekuse puudumist。
- `read_vec`: kirjutab elementide vahel järjekorras, ekvivalentne ühe `read`-i tõlgendamisega kokku liidetud puhvrile。
- `&mut T` edastab automaatselt。

`AsyncWriteRent` kirjutab järjest omast puhvrit。

- `write`: üks kutse esitab maksimaalselt korra, lühike loendus on normaalne; `Ok(0)` tähendab tühja puhvrit või vastuvõtja mittesuvast。
- `write_vec`, `flush`, `shutdown`。
- `&mut T` edastab automaatselt。

`AsyncReadAtRent` lugemine `&self`-iga nihkes kohas, ei liiguta failinupud; nii `&T` kui `&mut T` edastavad。

`AsyncWriteAtRent` kirjutamine `&mut self`-iga nihkes kohas, ainuvaldus vältimaks ristumist; `&mut T` edastab。

`AsyncReadManaged` laenab välja lugemisakna, vältides bajeti kaupa kopieerimist。

- `fill_buf`: tagastab kohe lugemisvõimaliku akna, tühi aken tähendab sisendi lõppu, laenu ajal ei saa voogu enam liikuda。
- `consume`: tõmbab eelmise akna otsast välja `amt` bajetti; ei tohi ületada selle akna pikkust, implementatsioon võib lõikata või panikada。
- `&mut T` edastab automaatselt。

`LocalSpawn` lisab oma tuuma ritta mahutatud ülesande, ülesandele ei kuulu `Send`, suudab haarata `Rc` ja `RefCell` jms ühe lõu seisundit; `&T` ja `Rc<T>` edastavad。

`Clock` loeb oma tuumalt monotoonse nanosekundis, alguspunkt on valdav, võrrelda ainult sama kellaga lugemistega; `&T` ja `Rc<T>` edastavad。

`ReclaimHook` tellib tsükli madala sagedusega hääletu korduslõpetuse, `on_reclaim` saab `now_ns` ja kook otsustab, palju seisundit vabastada; meetod võtab `&self`, registreeritakse otse `Rc<dyn ReclaimHook>`-ina; `&T` ja `Rc<T>` edastavad。

### Vead ja tulemused

`BufResult<T, B>` on `(io::Result<T>, B)`, isegi nurjumisel antakse puhver koos tagasi, saab otseselt `let (res, buf)` dekonstrueerida。

`TraitError` katteb `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` ja `InvalidArg`, teisendatav `io::Error`-iks: `Io` edastatakse originaalis, ülejäänud variandid kaardistatakse vastavalt `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` ja `InvalidInput`-ile。

`assert_size!` fikseerib kompili ajas bajetisuuruse: `assert_size!(T, 64)` täpselt 64 võrdne, `assert_size!(T <= 24)` keelab ainult üle 24。

`assert_align!` fikseerib kompili ajas joonduse: `assert_align!(T, 64)` nõuab joondust täpselt 64 bajeti。
