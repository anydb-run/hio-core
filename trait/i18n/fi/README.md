[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio-suoritusajan puhtaa sopimuskerros, joka kattaa puskurien siirron, hajonta-keruun, datagrammien erikäsittelyn, laitteistotopologian, ydinrajan herättämisen sekä alustan, protokollan ja tiedostoajurin rajapinnat.

Suorittuneiden järjestelmäaukausten siirron aikana puskuri on silti säilytettävä, joten `IoBuf` jakaa puskur token ja ytimen vaatimaan osoitteen ja pituuteen; token palauttaa puskurin kutsun palautuessa.

Samman rakenteen token kirjoittaa suoraan alkuperäiseen kasupuskuriin; purkaminen ja palautus eivät aiheuta lisämääräyksiöitä. Erirakenteella token käytetään erillistä tokentaulukkoa, ja purketyt elementit palautetaan laajennettaessa.

## Keskeiset ominaisuudet

- Nolla ulkoisia riippuvuuksia: vain standardikirjasto, virheet ja diagnostikka kirjoitettu käsin; ylempää tasolle läpinäkyvästi reititettäväksi.
- Yksittäinen puskuri ilman lisämääräyksiöitä: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` ja mukautetut kiinnon pituuden puitteiden purkaminen siirtää vain omistajuuden.
- Konttien paikallinen uudelleenkirjoitus: `Vec<B>` ja `Box<[B]>` kirjoittavat suoraan alkuperäiseen kasupuskuriin, kun token ja elementin rakenne ovat samat; erilaisella rakenteella tokentaulukko varataan erikseen. Paniikki purkamisvaiheessa palauttaa jo luodut tokent, ei elementeitä vuota.
- Nolla alustahaaraa: ei yhtään alustakohtaista ehdollista käännöstä; havaitseminen, ydinsitoutus ja herättäminen toteutetaan kunkin järjestelmän backendin puolella.
- Ainoa tuontipolku: kaikki julkiset tyypit tuodaan suoraan krateen juuresta, esimerkiksi `hio_trait::UdpBatch`.
- Käännösaikainen rakenneväite: `assert_size!` ja `assert_align!` kiinnittävät keskeisten rakenteiden tavukoon ja tasauksen.

## Käyttö ja rajapinnat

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

Koko esitys: [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Rajapinnat

Puskuri, hajonta-keruu ja erikäsittelyn piirteet ovat `unsafe`:a: toteuttajan on varmistettava osoitteen vakaus lainan aikana ja tokenin omistavan allokaation omistajuuden kokonaan.

### Puskurien siirto

`IoBuf` lukupuskuri.

- `as_init`: alustettu etuosuus.
- `buf_ptr` / `buf_len` / `is_empty`: etuosuuden osoite, pituus ja tyhjyystarkistus.
- `into_raw`: purku omistajatokeni, osoite ja pituus.
- `from_raw`: palauta puskuri tokenin avulla; hyväksyy sekä luku- että kirjoituspurkutien tokenit.

`IoBufMut` kirjoituspuskuri, perii `IoBuf`in ja `SetLen`in.

- `as_uninit`: koko kapasiteetin alustamaton näkymä.
- `buf_mut_ptr` / `buf_cap`: kirjoitettava osoite ja kokonaiskapasiteetti.
- `into_raw_mut`: purku token, kirjoitettava osoite ja koko kapasiteetti.

`SetLen` säätää näkyvää alustettua pituutta.

- `set_len`: uusi pituus ei saa ylittää kapasiteettia, sen alla olevat tavut on alustettava; pusku ilman jäljellä olevaa kapasiteettia pysyy kokonaan näkyvissä.

`IoBuf` toteutettu tyypeille `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` ja `&'static str`; `IoBufMut` ja `SetLen` vain kolmelle ensimmäiselle.

### Hajonta-keruu

`IoSliceRaw` ja `IoSliceMutRaw` ovat `#[repr(C)]`-taulukkorivejä vastaavasti `iovec`-muotoa; molemmat tarjoavat tyhjän rivin vakion `EMPTY`. `WSABUF`:n rakenne eroaa, joten kenttäkohtainen muunnos on tehtävä.

`IoVecBuf` lukupuskurivektori.

- `vec_len` / `total_len`: elementtien lukumäärä ja alustettujen pituuksien summa.
- `into_raw_vec`: kirjoittaa `min(vec_len, dst_li.len())` taulukkoriviä, palauttaa kirjoitetun määrän.
- `from_raw`: palauta kontti tokenin avulla.

`IoVecBufMut` kirjoituspuskurivektori.

- `vec_len` / `total_cap`: elementtien lukumäärä ja kapasiteettien summa.
- `into_raw_mut_vec`: kirjoittaa `min(vec_len, dst_li.len())` kirjoitettavaa taulukkoriviä.
- `from_raw`: palauta kontti tokenin avulla.
- `set_vec_len`: jakaa kokonaispituuden elementeille järjestyksessä, jäljelle jäävät elementit nollataan.

`[B; N]` sijoittaa tokent pinoon; `Vec<B>` ja `Box<[B]>` kirjoittavat paikalleen kun token ja elementin rakenne ovat samat, erilaisella rakenteella luodaan erillinen tokentaulukko.

### Datagrammien erikäsittely

`UdpBatch` datagrammien erikoko yhtä kutsua varten lähetettäväksi.

- `batch_len` / `batch_cap`: nykyinen datagrammien määrä ja maksimiosien lukumäärä.
- `into_raw_batch`: kirjoittaa yhtä aikaa kuormitusrivit ja kohdeosoitteet, kirjoitettava määrä on `batch_len`, kuormitustaulukon ja osoitetaulukon pienin arvo.
- `from_raw_batch`: palauta eri tokenin avulla.

`UdpBatchMut` datagrammien erikoko yhtä kutsua varten vastaanotettavaksi.

- `batch_len` / `batch_cap`: osien lukumäärä ja maksimiosien lukumäärä.
- `into_raw_mut_batch`: kirjoittaa kirjoitettavat kuormitusrivit.
- `from_raw_mut_batch`: palauta eri tokenin avulla.
- `set_batch_len`: sovelta metadataa järjestyksessä, raportoimatta jääneet lopput osat nollataan, `batch_len` ei muutu.

`UdpPktMeta` yksittäisen datagramman suorituksen metadata.

- `addr`: lähteosoite vastaanotettaessa tai kohdeosoite lähetettäessä.
- `len`: kuorman pituus.
- `gso_seg`: vastaanottopuolen offloadin raportoima segmentin tavukoko, ei segmenttien määrä.
- `ecn`: datagramman eksplisiittinen ruuhdan ilmoitusbitti (ECN).

### Laitteistotopologia ja ydinsitoutus

`Topology` kuvaa prosessin käytettävissä olevat logiikat ytimet ja valitsee ydinsitoutuksen kohteet sijoitussuunnitelman mukaisesti.

- `probe`: havaitsee paikallisen topologian.
- `allowed_cpu_li`: prosessin sallitut ydinosat, joihin on heijastettu kontin `cpuset`- ja `taskset`-rajoitukset.
- `select_core_li`: valitsee `Placement`-strategian mukaan enintään `cnt` ydintä; jos `cnt` on 0 tai käytettävissä oleva joukko on tyhjä, palautetaan tyhjä taulukko.
- `pin_current` / `pin_verify`: sitoo nykyisen threadin määrättyyn ydtimeen ja lukee uudelleen varmistaakseen.

`Placement` oletuksena `PerfCoreFirst`: ensin kaikki suorituskyvyn ytimen pääthreadit, sitten energiatehokkuusydin pääthreadit, lopuksi täydennetään molempien ydintyyppien hyperthread-sisarukset; `Auto` täyttää ensin fyysiset ytimet ja käyttää sitten sisarusydin, ei erota suur- ja pieniytimiä; `PinList` säilyttää kutsujan järjestyksen, hylkää numerot käytettävissä olevan joukon ulkopuolelta, toistuvat numerot säilytetään vain ensimmäinen esiintyminen.

`CpuInfo` tallentaa `id`:n, `kind`:in (`Perf` / `Eff`), `numa`n ja `smt_group`:n; saman fyysisen ytimen threadit jakavat `smt_group`:in. `CoreId` ja `NumaId` ovat vastaavat tunniste-tyypit.

### Ydinrajan herättäminen ja tuho-liput

Jokainen ydin omistaa eksklusiivisesti oman `!Send`-tehtävätilansa; toinen ydin tai ulkoinen thread ei voi vapauttaa sitä. `DropTicket` lähettää vain osoittimen ja vapautusfunktion takaisin luomiselle ydintä, ja sen thread suorittaa vapautuksen.

- `RemoteWake`: `wake` keskeyttää kohdeydin tapahtulosykliä; `wake_from_core` reitittää oletuksena `wake`:iin, backend voi erikseen käyttää suoraa lähetyspolkua.
- `DropReturn::send_ticket`: tuottaja lähettää lipun takaisin kohdeydin; epäonnistuessaan lippu otetaan takaisin, voidaan yrittää uudelleen tai varata vapautus omistavan ydintä oleessaan saavutettavissa.
- `WakeSink`: kohdeydin puolen lipujono; `drop_return` hakee tuottajan kahvan, `drain_ticket_li` suorittaa liput yksi kerrallaan ja palauttaa määrän, `has_pending` kertoo pääselille onko pois tyhjennettävä; closure on suoritettava tai lippu pidettävä, hylkäys vuotoilee sen suojattua allokaation.
- `DropTicket`: `unsafe new` kääreet osoittimen ja vapautusfunktion, `exec_on_owner` suorittaa omistavalla ydintä; ei ole `Copy` eikä `Drop`, samaa lippua ei voi suorittaa kahdesti; hylkäys on eksplisiittinen vuoto eikä hiljainen vapautus väärässä threadissä.

### Alusta ja yhteinen verkkoprotokolla

`Platform` valitsee backendin kerran ja yhdistää `Topo`:n, `Wake`:n ja `Driver`in.

- `probe_topo`: havaitsee laitteistotopologian.
- `new_driver`: luo `DriverCfg`:n mukaisesti tapahtulosykli-ajurin ja herätyskahvan; ajuri palautetaan `Rc`:na ja se pysyy luoneensa threadissä.

`IoDriver` ajaa yhdellä ydin-threadilla.

- `flush_submit`: jättää jonossa olevat operaatiot, palauttaa ytimelle luovutetun määrän; `submit_all` määrää, kuinka monta jokaisella kierroksella jätetään.
- `submit_wait`: jättää ensin ja odottaa sitten valmiutta; `None` odottaa valmiutta, herätystä tai signaalia, `Some` rajaa odotusaikaa.
- `reclaim_idle`: tyhjennyskoukku, noin kerran sekunnissa, oletuksena tyhjä toteutus.
- `local_wake`: hakee kyseisen syklin herätyskahvan.

`DriverCfg` kuvaa renkaan kapasiteettia, yhteinen kaikille backendeillemme.

- Oletuksena `sq_cap` on 256, `cq_mult` on 2, `fixed_fd_cap` on 0, `submit_all` on `true`.
- `cq_mult` on suoritusjonon kerroin suhteessa lähetysjonoon; suurempi kuin 1 voi imeä suorituksia, jotka saapuvat, kun sykli on vilkas.
- Kun `fixed_fd_cap` on 0, deskriptorien kiinteä rekisteröinti suljetaan ja backend palautuu operaatioittaiseen deskriptorien jättämiseen.
- Kun `submit_all` on tosi, jokaisella kierroksella jätetään kaikki jonossa olevat operaatiot, muuten ne jaetaan erikseen.

`NetDriver` määrittää `IoDriver`in päällä vain kahvat ja puskuripoolit.

- Yhteistyöt: threadien välillä siirrettävä `UnboundSock`, ajurin pitämä `Sock` ja `BufPool`, sekä poolista otettu `ManagedBuf`.
- `sock_open` / `sock_adopt`: ensimmäinen avaa ja konfiguroi rekisteröimättömän kahvan ajurin threadissä, palautettu `UnboundSock` on siirrettävä threadien välillä; jälkimmäinen ottaa haltuunsa kohdeydin threadissä, jokainen kahva otetaan haltuunsa vain kerran.
- `sock_from_std_tcp` / `sock_from_std_udp`: ottaa haltuunsa jo kytketyt tai sitotut standardikirjaston kahvat, ei avaa deskriptori uudelleen.
- `buf_pool_new`: luo puskuripoolin, jossa on `buf_cap` puskur `buf_len` tavua.
- `sock_close`: sulkee kahvan, valmiina vasta kun ydin on vapauttanut deskriptorin.
- `sock_drop`: synkroninen purkussopimus, oletuskaana hylkää käsitteet suoraan. Ylemmän tason purkuvaihe vapauttaa sen kautta kutsuvalla säieellä ilman muistivarauksia, ei jonoita tehtäviä eikä edellytä tapahtukierroksen toimimista; taustatoteutukset voivat ohittaa välittömästi palauttaakseen rekisterin tai valmiin paikan.

`Domain` on `V4` / `V6`, `from_addr` hakee perheen osoitteen perusteella. `SockType` on `Stream` / `Dgram`. `SockCfg` kuvaa avaamisvaihtoehtoja: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` ja `v6_only`; oletuksena kaikki on pois tai `None`, järjestelmä päättää.

### Protokollat ja tiedostoajurit

`TcpDriver` tarjoaa `NetDriver`in päällä tavuvirtojen operaatiot.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: palauttaa rekisteröimättömän kahvan ja vastapuolen osoitteen; kahva otetaan haltuunsa myöhemmin `sock_adopt`:in avulla.
- `tcp_connect` / `tcp_connect_with`: jälkimmäinen voi kantaa ensimmäisen kuorman käskelyn sisällä; backendit, jotka eivät voi kantaa, lähettävät sen yhdistyksen valmiutuksi.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: viimeinen hakee suoraan poolista `ManagedBuf`in eikä enää palauta tavumäärää.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kun zero-copy ei ole käytettävissä, palautuu tavalliseen lähettämiseen; palauttaa ytimelle luovutetut tavut, ei takaa kopiottomuutta.
- `tcp_shutdown`: puolisuoritus tai täysi sulkeminen `Shutdown`-arvon mukaan.

`AsDriverSock<D>` paljastaa ajurin ja kahvan socketin kääreestä: `driver` palauttaa `&Rc<D>`, `driver_sock` palauttaa `&D::Sock`.

`KtlsKey` säilyttää ytimen TLS-offloadin avainmateriaalin: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` ja `seq`; `key_slice` / `iv_slice` palauttaa vain voimassa olevat tavut; `Debug` piilottaa avaimen; tuhotuksessa käytetään volatile-kirjoituksia nollaukseen. `KtlsVersion` on `Tls12` / `Tls13`, `KtlsCipher` on `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` tarjoaa valinnaisen offloadin: oletuksena `ktls_raw_fd` palauttaa `None`n, `install_ktls` palauttaa tuen puutteen; `&T` ja `&mut T` reititetään automaattisesti.

`UdpDriver` tarjoaa sekä asynkronisen että ei-blockaavan reitin.

- `udp_bind` / `udp_connect` / `udp_local_addr`; yhdistyksen jälkeen on käytettävissä edullisemmat kytketyt datagrammokutsut.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend voi ottaa vastaan ja jättää huomiotta; `gso_max_seg` on segmentin kuorman tavumäärä, 1 merkitsee saatettavuutta.
- `udp_recv_from` / `udp_send_to`: yksittäinen datagramma.
- `udp_recv_batch` / `udp_send_batch`: palauttaa datagrammien lukumäärän, ei tavumäärän.
- `udp_send_gso`: jakaa `seg_size`:n mukaan peräkkäisiin segmentteihin, palauttaa kuorman kokonaistavumäärän, ei segmenttien määrän.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: yrittää vain kerran; vain `WouldBlock` tai `EAGAIN` palauttaa `None`.

`UdsDriver` yhdistää paikalliset streamit polun kautta.

- `uds_bind`: luo ja sitoo kuuntelukahvan, ajuri pitää suoraan.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`：Lähettää ja vastaanottaa natiiviavainlistat atomisesti viestin yhteydessä.

`WatchDriver` ja `MountWatchDriver` yhdistävät järjestelmävalvonnan ja levyasennon kiinnitys- ja irrotustapahtumat samaan tapahtumasilmukkään.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` ja `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` ja `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` ja `TtyDriver` tarjoavat alustariippumattoman prosessiluonnin ja terminaalitilan rajapinnat, joissa `ProcSignal` kattaa `Interrupt`-, `Terminate`-, `Kill`-, `Suspend`- ja `Resume`-signaalit.

`FsDriver` tarjoaa `IoDriver`in päällä tiedosto- ja hakemistotoimintoja.

- `direct_supported`: oletuksena `false`; tosi-ollessa kutsuja yrittää `OpenOpt::direct`:a.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: kuluttaa kahvan; käytöksen sulkee jälkeen on käännösvirhe.
- `file_drop`: synkroninen purkussopimus, oletuskaana hylkää käsitteet suoraan. `File`:n purkuvaihe vapauttaa sen kautta kutsuvalla säieellä ilman muistivarauksia, muodostaen `file_close`:n kanssa kaksiraiteisen ratkaisun; taustatoteutukset voivat ohittaa synkronisesti palauttaakseen deskriptorin ja lukutilan.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` kuvaa avausvaihtoehtoja: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` ja `mode`; oletuksena ei vaadita oikeuksia, `mode` on oletuksena `0o666`. Jos backend ei voi toteuttaa `direct`:ä, avaus epäonnistuu eikä hiljaista suojausta käytetä; `no_cache` voidaan ohittaa.

`SyncMode` on `Data`, `Barrier` ja `Full`; jälkimmäinen on vahvin, kun laite on heikompi, suoritetaan käytettävissä oleva vahvin siirto ja raportoitu onnistuminen. `Advise` on `DontNeed`, `Sequential` ja `Random`.

`FileStat` sisältää `size`, `is_file`, `is_dir` ja `mtime_ns`; muutosaika on merkillistettynä nanosekuunteina ja voi olla ennen epochia. `DirEntry` sisältää `name`:n, `is_file`:n ja `is_dir`:n; `name_str` palauttaa `None`:n, jos nimi ei ole UTF-8-muotoista.

`AsDriverFile<D>` paljastaa `driver`:n ja `driver_file`:n. `SendFileDriver` edellyttää sekä `TcpDriver`in että `FsDriver`in, `send_file_raw` siirtää tiedoston välinen virtakahaan, palauttaa siirrettyjen tyyppien määrän.

### Streampiirteet ja aikajanoittamisen koukut

Streampiirteet lainaa vain omistajuuden, palautetut futuret eivät ole `Send`-rajoitettuja, `use<..>` sieppaa lainauksen tarkasti, joten kääreet voivat pitää `&mut`:a `.await`:n yli.

`AsyncReadRent` lukee sekvenssin omalle puskurille.

- `read`: onnistuessaan `Ok(n)` on välillä `0..=buf_cap()`, puskuri on alustettu näiden `n` tavun etuosuudella; `Ok(0)` tarkoittaa syötteen loppua tai kapasiteetin puutetta.
- `read_vec`: kirjoittaa elementtien yli järjestyksessä, vastaavasti kuin yhteenliitetty puskuriin tehty `read`.
- `&mut T` reitetetään automaattisesti.

`AsyncWriteRent` kirjoittaa sekvenssin omalta puskurilta.

- `write`: yksi kutsu jättää enintään kerran, lyhyt lukumäärä on normaalia; `Ok(0)` tarkoittaa tyhjää puskuria tai vastaanottajan ei enää ota vastaan.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` reitetetään automaattisesti.

`AsyncReadAtRent` lukee `&self`:llä siirron kohdasta etenee tiedoston osoitinta; `&T` ja `&mut T` molemmat reitetetään.

`AsyncWriteAtRent` kirjoittaa `&mut self`:llä siirron kohdasta, eksklusiivisesti estämään sekaantumisen; `&mut T` reitetetään.

`AsyncReadManaged` lainaa luku-ikkunan, välttäen tyyppi kerrallaan kopiointia.

- `fill_buf`: palauttaa välittömästi luettavan ikkunan; tyhjä ikkuna tarkoittaa syötteen loppua, lainan aikana virta ei voi enää edetä.
- `consume`: poistaa edellisen ikkunan alusta `amt` tavua; ei saa ylittää kyseisen ikkunan pituutta, toteutus voi katkaista tai panikoita.
- `&mut T` reitetetään automaattisesti.

`LocalSpawn` asettaa pakkauksen tehtävän jonoon omaavalle ydintä; tehtävä ei ole `Send`, voi siepata yksithread-tilan kuten `Rc` ja `RefCell`; `&T` ja `Rc<T>` reitetetään.

`Clock` lukee monotoniset nanosekunnit omaavalta ydintä; nollapiste on mielivaltainen, vain saman kellon lukemia voi verrata; `&T` ja `Rc<T>` reitetetään.

`ReclaimHook` tilaa syklin matalatahdistyksen tyhjennyksen; `on_reclaim` saa `now_ns`:n ja koukku päättää, kuinka paljon tilaa vapautetaan; metodi ottaa `&self`:n, voi rekisteröidä suoraan `Rc<dyn ReclaimHook>`:na; `&T` ja `Rc<T>` reitetetään.

### Virheet ja tulokset

`BufResult<T, B>` on `(io::Result<T>, B)`, palauttaa puskurin takaisin myös epäonnistuessa; voidaan dekonstruoida suoraan `let (res, buf)`:llä.

`TraitError` kattaa `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` ja `InvalidArg`; voidaan muuttaa `io::Error`:ksi: `Io` välitetään sellaisenaan, muut variantit kartoitetaan `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` ja `InvalidInput` -virheiksi.

`assert_size!` kiinnittää tavukoon käännösaikana: `assert_size!(T, 64)` vaatii tasan 64:tä, `assert_size!(T <= 24)` kieltää vain yli 24:n.

`assert_align!` kiinnittää tasauksen käännösaikana: `assert_align!(T, 64)` vaatii tasauksen olevan tasan 64:tä tavua.
