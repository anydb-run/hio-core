# hio_queue

hio-ajonaikaisjärjestelmän lukittomat jonot ja prosessien välistä jaettua muistia käsittelevät komponentit. Se tarjoaa rajoitetut renkaat, kapasiteetiltaan 1:n luovutukset, rajoittamattomat lohkojonot sekä jaetun muistin kartoitusten päälle rakennetut renkaat ja sivutetut slab-alueet. Herätyspuolella on kolmitilainen merkki, topologiaa huomioiva takaa-ajautuminen, prosessin sisäinen osoiteodotus sekä prosessien välinen futex- ja wait-on-address-ajoittaja.

Jono käyttää itse ainoastaan atomiopeeraatioita; pysäytykset ja herätykset toteutetaan alustan järjestelmäsoitoilla, ja järjestelmissä, joissa ei ole osoiteodotusprimitiivejä, palaututaan prosessin sisäisiin ehtomuuttujoiden taulukoihin. Prosessin sisäiset renkaat, yhden paikan luovutukset ja lohkojonot päätyvät kaikki `RawQueue`-rajapintaan, joten valitsimen ja odotuslogiikan ei tarvitse eritellä jonojen konkreettisia tyyppejä.

## Suorituskykyarvio

${ ./bench.md }

## Keskeiset ominaisuudet

- Välimuistirivien eristys: `CachePad` kohdistetaan kohdearkkitehtuurin välimuistirivien mukaan (x86_64, aarch64, arm64ec ja powerpc64 käyttävät 128 tavua), jolloin tuottajan ja kuluttajan osoittimet sijoittuvat eri riveille ja vältetään pseudokilpailu.
- Rajoitettu rengas: `SpscRing`, `MpscRing` ja `MpmcRing` järjestävät paikka-alueet loogisen kapasiteetin mukaisesti; liput ohittavat kunkin kierroksen käyttämättömät loppupaikat, eikä tuottaja lue kuluttajan osoitinta nopealla polulla. `SpscRing` ja `LazySpscRing` tukevat massasyöttöä ja massapoistoa, `MpscRing` tukee massapoistoa; `LazySpscRing` ei varaa paikkojen muistia ennen ensimmäistä kirjoitusta.
- Yhden paikan luovutus: `OneSpsc` käyttää yhtä paikkaa ja atomista tilasanaa, kun taas `OneMpsc` ja `OneMpmc` käyttävät kahta paikkaa ja lippuja; looginen kapasiteetti on kiinteästi 1, data säilytetään inline-muodossa eikä dynaamista muistia varata.
- Lohkojono: `SpscSeg`, `MpscSeg` ja `MpmcSeg` ovat kapasiteetiltaan rajoittamattomia. Viestit järjestetään lohkoiksi, ja luettujen lohkojen paikat palautetaan varaosastolle, joten vakaassa tilassa allokatoria ei kutsuta jatkuvasti uudelleen.

  Jokaisella lohkon sisäisellä paikalla on tilat `WRITE`, `READ` ja `DESTROY`; viimeinen lukija vapauttaa koko lohkon.

  Tuottajat lunastavat lippuja CAS-operaatiolla. Lohkon viimeisen vapaan paikan lunastanut tuottaja asentaa seuraavan lohkon ennen arvon kirjoittamista, jolloin kuluttaja ei etsiessään seuraavaa lohkoa ohita jo vapautettua lohkoa.

  `MpscSeg`-kuluttajat lukevat vain julkistettuja paikkoja; `MpmcSeg`-kuluttajat lunastavat ensin lipun ja odottavat sitten vastaavan tuottajan kirjoittavan arvon.

  Rajoittamattomalle MPMC:lle on lisäksi tuottajatiilien mukaan jaoteltu `MpmcShardSeg`: jokainen kaista on itsenäinen lohkojono, jolla on oma täydellinen vapautusprotokollansa. Tuottajat ja kuluttajat eivät enää kilpaile samasta lipputilasta, ja kuluttajat skannaavat `used`-bittikuvion perusteella vain käytössä olevat kaistat.

  Kaistat asennetaan tarpeen mukaan, ja jokaiselle tallennetaan vain pieni määrä varalohtoja; käyttämättömiin kaistoihin ei varata viestilohkoja.
- Herätysmerkki: `AwakeFlag` ylläpitää tiloja `IDLE`, `NOTIFIED` ja `AWAKE`. `mark_notified` palauttaa suoraan, jos kohde on jo hereillä. Jos havaitaan, että jonkun muun herätys on vielä käynnissä, odotetaan ensin lunastuksen päättyminen; jos herätys peruutetaan, paikka lunastetaan uudelleen ja järjestelmäsoitto käynnistetään. `reset_to_idle` palauttaa tilan kiistassa nukkumisen kanssa, jotta herätyksiä ei katoa.
- Yhdistetty nukkumisportti: `SleepGate` kokoaa portin tilan, välimuistirivien täytteen sekä `light_barrier`/`heavy_barrier`-parit yhteen kohtaan valitsimen, ajonaikasytimen ja käyttöliittymäkierron yhteiskäyttöön. Tilat ovat `IDLE`, `ARMED`, `PENDING` ja `SIGNALED`: lunastuksen jälkeen pysähdytään ensin tilaan `PENDING`, ja vasta onnistuneen herätyksen jälkeen tila muutetaan `SIGNALED`iksi. Epäonnistuttuessa palataan tilaan `ARMED`, jolloin käynnissä olevan lunastuksen näkevä osapuoli odottaa sen päättyvää eikä käsittele toimittamatonta herätystä ilmoitettuna. `AwakeFlag` peruuttaa herätyksen epäonnistuessa `NOTIFIED`-bitin, jotta uudelle yritykselle ei jää esteeksi edellinen merkintä.
- Kertaluovutus: `oneshot` julkaisee arvon ja käynnistää herätyksen yhdellä `fetch_or`-operaatiolla, jolloin vastaanottaja voi noutaa arvon yhdellä lukukerralla. Asynkroniset herättimet tallennetaan inline-muodossa, eikä niitä kloonata uudelleen toistuvissa kyselyissä. Ominaisuus tukee asynkronista kyselyä, estämätöntä vastaanottoa, vastaanottajan peruutuksen sekä drop-pohjaista sulkemista.
- Takaa-ajautuminen ja pysäytys: `Backoff` ja `BackoffCfg` etenevät kahden tason budjetin mukaan, ensin pyörityksenä ja sitten prosessorivuoron luovuttamisena. Oletusarvot valitaan arkkitehtuurin ja käytettävissä olevien CPU-määrien perusteella, ja `set_cfg` voi korvata globaalin konfiguraation. `park`-moduuli tarjoaa prosessin sisäiset `wait`, `wait_timeout`, `wake_one` ja `wake_all` sekä epäsymmetriseen porttiin liittyvän `Doorbell`-mekanismin.
- Alkuperäinen jono-rajapinta: `RawQueue` yhdistää syöttö-, poisto-, pituus- ja kapasiteettikyselytoiminnot. `RawSelectQueue` käyttää `try_select`-operaatiota tokenin noutamiseen ja `read_token`-operaatiota elementtien siirtämiseen; MPMC-toteutus varaa paikan valintavaiheessa.
- Jaetun muistin pään sijaintitunnus lasketaan paikallisella FNV-1a-algoritmilla, eikä jaetuissa renkaissa tai slab-alueissa käytetä hash-kirjastoa; `ihash` käytetään ainoastaan Windows-nimellisten semaforien odotustaulukon välimuistiin.
- Prosessien välinen odotus: `OsSharedPark` toteuttaa [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs)-kirjaston `SharedPark`-rajapinnan. macOS käyttää `os_sync_wait_on_address`-operaatiota ja Linux `FUTEX_WAIT_BITSET`-operaatiota sekä monotonisen kellon aikarajaa. `ShmParkTable` ja `ShmParkCtx` sijoittavat odotuslukumäärätaulukon jaetulle kartoitukselle ja muuntavat sijainnit kartoituksen perusosoitteesta lasketuiksi siirtymiksi.
- Jaetun muistin renkaat ja slab-alueet: `ShmSpscRing` ja `ShmMpscRing` esittävät sisäiset osoittimet kartoituksen perusosoitteesta laskettuina tavusijoittimina, joten ne voidaan liittää eri prosessien eri virtuaaliosoitteisiin. `ShmPagedSlab` tarjoaa tilannekuvalukemista kiinteiden sivujen, bittikuvion ja sukupolvikohtaisen seqlockin avulla.

## Ominaisuuksien hallinta

- `default`: ottaa samanaikaisesti käyttöön sekä `std`- että `shm`-ominaisuudet.
- `std`: ottaa samalla käyttöön `hio_trait/std`, `thiserror?/std`, `libc` sekä (vain Windows-kohteille) `ihash`. Lisäksi mukaan tulevat prosessin sisäinen osoiteodotus ja doorbell (`park`, `Doorbell`, `OsSharedPark`), `oneshot`-kertaluovutus, `ShmError`-virheen muuntaminen muotoon `std::io::Error` sekä CPU-määrän perusteella määritetty takaa-ajautumiskonfiguraatio. Windowsin nimellisten semaforien odotustaulukossa käytetään `ihash`-kirjastoa.
- `shm`: Tuotu `thiserror`-riippuvuus. Uudet tyypit: `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` sekä `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: Käytössä `std`-ominaisuus. Uudet kierron välimuistiset palautus- ja inflight-lukulaskurit (`spin_stat::Stats`, `take` ja `record_*`), joiden avulla mittaustyökalut voivat jäljitellä odotuksen kierteeseen; valitsimen laskurit sijaitsevat kohdassa `hio_chan::spin_stat`. Oletuksena pois päältä; käytössä jokainen palautusvaihe lisää muutamia käskyjä.

Kun `std` on pois (`--no-default-features`), koko paketti kääntyy `#![no_std]` + `alloc` -konfiguraatiolla: prosessin sisäiset renkaat, yksislot-jonot, segmentoidut jonot, `Backoff`, `AwakeFlag` sekä `ShmParkTable`/`ShmParkCtx` ovat edelleen käytettävissä, palautuksen luovutusvaihe degeneroituu `core::hint::spin_loop()`-silmukaksi ja aidat käyttävät puhtaita laitteiston `fence`-operaatioita; `park`, `Doorbell`, `OsSharedPark` ja `std::io::Error`-konversiot poistetaan. Kun `shm` on myös pois, jaetun muistin renkaat, jaetun muistin slab, `ShmError` ja `thiserror`-riippuvuudet poistetaan, eikä riippuvuuspuihin sisälly `std`, `libc` eikä `windows-sys`.

## Tiedorakenne

Vain ulkopuolelta polkuvitauksella viittaavat toteutukset säilyttävät `pub mod` (`backoff`, `barrier`, `park`, `spin_stat`); muut moduulit ovat privateja, ja julkiset kohteet viedään yhtenäisesti crate-en juuresta litistetyttenä.

- `src/lib.rs`: Moduulien deklarointi, ominaisuusovet ja julkinen vienti.
- `src/raw.rs`: `RawQueue` ja `RawSelectQueue` -trait.
- `src/pad.rs`: Cache-rivijärjestelyn kääre `CachePad`.
- `src/lap.rs`: Rajattun renkaan ticket-laskenta ja slot-kartutus.
- `src/heap.rs`: glibc-ympäristössä kasan palautuksen erittely, jotta jokainen vapautus ei laukaise `malloc_trim`-kutsua.
- `src/shm_util.rs`: Jaetun muistialueen järjestely, asettelulaskenta ja rajan tarkistusavustimet.
- `src/spsc_ring.rs`: Rajattu SPSC-renas ja lazy allokaation muunnos.
- `src/mpsc_ring.rs`: Rajattu MPSC-renas.
- `src/mpmc_ring.rs`: Rajattu MPMC-renas.
- `src/turn_ring.rs`: `MpscRing` ja `MpmcRing` yhteinen ticket-renas, sisäinen tyyppi, ei viedä ulospäin.
- `src/seg_spare.rs`: Segmentoidun jonon varalokkomäki `SparePool` ja lokkoprotokolla `SpareBlock`, sisäinen tyyppi.
- `src/one.rs`: Kapasiteetin 1 SPSC-, MPSC- ja MPMC-jonot.
- `src/seg_spsc.rs`: Rajaamaton SPSC-segmentoitu jono.
- `src/seg_mpsc.rs`: Rajaamaton MPSC-segmentoitu jono, yksittäinen ticket-ketju, tuottajien välinen globaali FIFO.
- `src/seg_shard.rs`: MPSC- ja MPMC-kaistojonojen yhteinen kaistamekanismi: kierron kaistan välimuisti, lazy asennustaulu, ensimmäisen asennuksen kilpailu, varalokkojen palautus, bittikarttanimi sekä tuho (`std`-ominaisuus).
- `src/seg_mpsc_shard.rs`: Rajaamaton MPSC tuottajikierron kaistoitu muunnos, jokaiselle kaistalle oma `MpscSeg`, saman kierron sisällä FIFO, kiertojen välillä järjestämätön (`std`-ominaisuus).
- `src/seg_mpmc.rs`: Rajaamaton MPMC-segmentoitu jono, yksittäinen ticket-ketju, tuottajien välinen globaali FIFO.
- `src/seg_mpmc_shard.rs`: Rajaamaton MPMC tuottajikierron kaistoitu muunnos, jokaiselle kaistalle oma `MpmcSeg`, kuluttaja nimii kaikki kaistat; saman kierron sisällä FIFO, kiertojen välillä järjestämätön (`std`-ominaisuus).
- `src/awake.rs`: Kolmioikeudistava herätyslippu.
- `src/sleep_gate.rs`: Uniovi `SleepGate`, sisältäen käynnissä olevan varausasen `PENDING`.
- `src/oneshot.rs`: Kertaluokan yksiarvojen siirto `OneshotTx`, `OneshotRx` ja `oneshot` (`std`-ominaisuus).
- `src/backoff.rs`: Kierteen ja luovutuksen palautus.
- `src/park.rs`: Prosessin sisäinen osoitteen odotus, herätys ja kello (`std`-ominaisuus).
- `src/barrier.rs`: Herätyksen rajan muistiaidadat, jaettu neljään ryhmään.
  - Epäsymmetriset parit: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linuxissa kun kiihdytetty `membarrier` rekisteröidään, kuumalla polulla ei ole laitteiston aita-operaatioita, Windowsissa käytetään `compiler_fence`-operaatiota ja kylmällä polulla `FlushProcessWriteBuffers`-kutsua; `light_barrier_free` raportoi, onko paikallinen kevyt puoli laitteiston aitaan vailla, jotta kutsuja voi valita kahden protokollan välillä.
  - Symmetriset SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW:n jälkeiset tarkistusavustajat: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - Pysäköinnin aita: `park_fence`.
- `src/park_shared.rs`: Prosessien välinen `SharedPark`-ajuri (`std`-ominaisuus) ja `std`-vapaan ympäristön jaettu odotustaulu.
- `src/shm_ring.rs`: Jaetun muistin SPSC- ja MPSC-renaat (`shm`-ominaisuus).
- `src/shm_slab.rs`: Jaetun muistin sivutus slab (`shm`-ominaisuus).
- `src/spin_stat.rs`: Kierron välimuistiset palautus- ja inflight-lukulaskurit (`spin-stats`-ominaisuus).
- `src/error.rs`: `ShmError` (`shm`-ominaisuus).

## Käyttö ja rajapinta

Prosessin renkaat, yksisloti-jonot ja segmentoidut jonot toteuttavat kaikki `hio_queue::RawQueue`:n. Työntämisen ja pop-puolen päätepistemenetelmät ovat `unsafe`: kutsujan on varmistettava, että jokaisessa jonossa on sallittu tuottajien ja kuluttajien määrä, SPSC:ssä yksi tuottaja ja yksi kuluttaja, MPSC:ssä useita tuottajia ja yksi kuluttaja, MPMC:ssä mielivaltaiset. `len`, `cap`, `is_empty` ja `is_full` ovat luku-puolella olevia osoittimia, joita voidaan jakaa turvallisesti. `MultiProducer`- ja `MultiConsumer`-merkinnät sallivat useat tuottajat tai kuluttajat, ja korkean tason kanavat rajoittavat päätepistekahvojen kloonitusta tämän perusteella. `LazySpscRing` toteuttaa vain `RawQueue`:n; loput rajatuista renkaista, yksisloti-jonoista ja segmentoiduista jonoista toteuttavat myös `RawSelectQueue`:n, joka mahdollistaa valitsimen kahden vaiheen lukuun.

### Rajattu rengas

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: Tämä esimerkki on ainoa tuottaja ja kuluttaja.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

Täysimittainen suoritettava versio löytyy osoitteesta `examples/queue_basic.rs` (demoi myös yksislotin luovutuksen ja segmentoidut jonot).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` ja `MpmcRing::new(cap)` luovat jonon, jonka logiikkakapasiteetti on `cap`.

`SpscRing` ja `LazySpscRing` tarjoavat `unsafe push_batch`:in ja `unsafe pop_batch`:in, `MpscRing` tarjoaa `unsafe pop_batch`:in (kutsujan on oltava ainoa kuluttaja). SPSC:n `unsafe pop_batch_mapped` etenee kuluttajan osoittimella myös kun karttasulkeesta tulee panik, jo poistetut slotit eivät lueta uudelleen; karttasulke ei saa kutsua samaa rengasta. `LazySpscRing` ei varaa slotitaulukkoa ennen ensimmäistä kirjoitusta, `is_allocated` ilmoittaa tilan.

`MpscRing` ja `MpmcRing` käyttävät yhteistä sisäistä lippula-rengasta `TurnRing`, osoittavat slotin lippunumeron mukaan, julkaisevat elementin `Release`-slotimargilla epäsymmetrisillä esteillä (tuottajalle kevyt este, odottajalle raskas este) parina valitsimen tyhjän jonon tunnistuksen kanssa; `MpscRing`:n kulutuspuoli kirjoittaa vain omaa välimuistisanalevyaan, ei suorita CAS:aa.

### Yksislotin luovutus ja segmentoidut jonot

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: Tämä esimerkki on ainoa tuottaja ja kuluttaja.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` ja `OneMpmc::new()` eivät ota kapasiteettia, logiikkakapasiteetti on kiinni yhdessä, tila ja sloti ovat inline rakenneobjektissa.

`SpscSeg::new()`, `MpscSeg::new()` ja `MpmcSeg::new()` luovat rajattoman jonon. `push` ei palauta virhettä, mutta on `unsafe`, kutsujan on oltava ainoa tuottaja; `try_pop` edellyttää samoin ainoaa kuluttajaa. `trim_spare` vapauttaa varapoolin lohkot ja palauttaa määrän.

### Herätys, taustautuminen ja parkitus

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Lähetin: palauttaa toden kun kohde on herännyt, ei sys-kutsua tarvita; jos vireillä oleva herätys ei ole vielä valmis, aloittaa sys-kutsun itse
let already_awake = flag.mark_notified();
// Kohde-silmukka: julkaisee IDLE:n, palauttaa onko kilpailevaa herätystä
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

Täysimittainen suoritettava versio löytyy osoitteesta `examples/wake_backoff.rs`.

`AwakeFlag`:n `new` palauttaa `AWAKE`-tilan; `set_awake` tyhjentää odottavat ilmoitukset, `reset_to_idle` julkaisee `IDLE`:n ennen nukkumista. `mark_notified` kirjaa herätyksen ja raportoi tarvitaanko tällä kertaa sys-kutsu: palauttaa toden kun kohde on herännyt; vain `NOTIFIED`-bitin ollessa asettuessa toisen lähetin sys-kutsu on yhä vireillä, ensin rajattu spin antaa odottaa sen valmiutta, jos kohde siirtyy `AWAKE`:ksi se katsotaan toimitetuksi, jos varaus peruutetaan se varataan uudelleen ja palautetaan epätosi, kutsuja aloittaa sys-kutsun.

`BackoffCfg::new(spin_limit, yield_limit)` määrää budjetin; `Backoff::new` käyttää nykyistä globaalia asetusta, `with_cfg` käyttää eksplisiittistä asetusta, `with_profile` vastaanottaa `HardwareProfile`:sta johdetun spin- ja yield-syvyyden, `for_selector_wait` on tarkoitettu valitsimen blokkivaihto-odotukseen. `spin`, `snooze` ja `yield_now` etenevät sarjassa, `is_done` raportoi budjetin loppumisen, `reset` aloittaa alusta. `set_cfg` ohittaa prosessin tason asetuksen, `active_cfg` palauttaa voimassa olevan asetuksen.

`hio_queue::park`-moduulin `wait`, `wait_timeout`, `wake_one` ja `wake_all` toimivat `AtomicU32`:llä. `Doorbell` tarjoaa `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ja `park_until`.

### Alkuperäinen jonoliittymä

`RawQueue` määrittelee `Item`in ja `IS_BOUNDED`:n sekä tarjoaa seuraavat menetelmät:

- `unsafe try_push_ptr`: siirtää elementin osoittimesta, onnistuessaan omistuoitus siirtyy jonolle.
- `unsafe try_push`, `unsafe try_push_one`: työntää arvona, epäonnistuessaan palauttaa alkuperäisen arvon; kutsujan on oltava jonon sallima tuottaja. `try_push_one` tekee vain yhden tarkistuksen: täysi rengas epäonnistuu välittömästi, ei suorita estävää lähetintä varten täyden renkan anteeksannon spinniä, jotta asynkroninen lähetys ja `try_send` voivat hallita uudelleenyritysbudjetin itse.
- `unsafe try_pop`, `unsafe try_pop_final`: popaa elementin; kutsujan on oltava jonon sallima kuluttaja, jälkimmäinen on tarkoitettu odotus- ja valintapolkujen uudelleentarkistukseen.
- `len`, `cap`, `is_empty`, `is_full`: kysely pituudelle ja kapasiteetille, rajattomassa jonossa `cap` palauttaa `None`:n.

`RawSelectQueue` lisää `Token`:n ja `CLAIM_ON_SELECT`:in sekä tarjoaa:

- `unsafe try_select`: yrittää valita seuraavan luettavan elementin ja palauttaa tokenin; kun `CLAIM_ON_SELECT` on tosi, varaa samanaikaisesti slotin.
- `unsafe read_token`: poistaa elementin tokenin perusteella.
- `unsafe drop_token`: hylkää lukemattomat paikkavaraukseen varatut tokenit; kutsu kun `CLAIM_ON_SELECT` on true.

`MpmcRing`:n, `OneMpmc`:n, `MpmcSeg`:n ja `MpmcShardSeg`:n `CLAIM_ON_SELECT` on true, muissa toteutuksissa se on false.

`CachePad<T>` kohdistaa arvon välimuistiriville; se rakennetaan `CachePad::new`:llä, ja julkiset kentät sisältävät arvon suoraan.

### Prosessien välinen odotus

`OsSharedPark` toteuttaa `hio_trait::SharedPark`:n metodit `wait_u32`, `wake_one` ja `wake_all`. macOS ratkaisee symbolin `os_sync_wait_on_address` komennolla `dlsym`, Linux käyttää `FUTEX_WAIT_BITSET`-operaatiota ja monotonisen kellon päättymisaikaa, Miri käyttää prosessin sisäistä taulukkoa; muilla järjestelmillä palautetaan `Unsupported`. Prosessin sisäinen taulukko jakaa odottajat osoitteen hašauksen perusteella lokeroihin, `wake_one` herättää koko lokeron, ja muut lokerossa odottavat tarkistavat omat arvonsa sekä pysähtyvät uudelleen; konfliktiosoitteiden herätykset eivät katoa.

`ShmParkTable<BUCKET>` on jaetun muistin alussa sijaitseva odotuslukumäärätaulukko, joka sisältää kentät `magic`, `region_hash` ja `wait_cnt_li`; `init_in_place(region_hash)` suorittaa alustuksen. Jokaisen lokeron sanassa korkeammat 16 bittiä sisältävät kierretyn epochin ja alemmat 16 bittiä kyseisen epochin odotuslukumäärän. Windowsissa prosessien välinen odotus vaihtaa 16 nimettyä semaforia vuorollisesti arvon `epoch & 15` perusteella, jolloin saman lokeron eri osoitteet eivät varasta toistensa herätyksiä.

`ShmParkCtx::new(table, base_addr)` sitoo odotustaulukon nykyisen prosessin kartoitetun perusosoitteeseen, ja `rel_offset` muuntaa atomisen osoitteen kartoituksen sisäiseksi siirtymäeksi. Windowsissa tämä konteksti hallitsee prosessien väliseen odotukseen avattujen nimettyjen semaforien käsittelytietoja ja sulkee ne kontekstin tuhoutumisen yhteydessä komennolla `CloseHandle`; prosessikohtaista pysyvää välimuistia ei enää ole.

### Jaetun muistin rengas ja sivutusrakenne

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Täydellinen toimiva versio on tiedostossa `examples/shm_ring.rs`.

`ShmSpscRing`:n ja `ShmMpscRing`:n jaetun muistin perusosoite on kohdistettu vähintään 128 tavulle; `ShmRingHdr`, `ShmProducerLine` ja `ShmConsumerLine` sijaitsevat siirtymillä 0, 128 ja 256. Molempien rengastyyppien elementtityypin on toteutettava `Copy`. `ShmPagedSlab` edellyttää tyyppiä `ShmPlain`, eli `Copy`-tyyppiä, jolla ei ole paddingia eikä osoittimia ja jonka kaikki bittikuvioita ovat kelvollisia; skalaarit ja taulukot on jo toteutettu. `usize` ja `isize` käytetään molempien osapuolten samalla sanaleveydellä, ja arkkitehtuurien välisessä jakamisessa on siirryttävä kiinteäleveytsisiin typpeihin.

`#[repr(C)]`-määrittelyn mukaiset mukautetut struktuurit voi toteuttaa itse, kun kentissä ei ole paddingia:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Kentät ovat tiiviisti peräkkäin ilman paddingia, ja kaikkien kokonaislukujen bittikuvioita ovat kelvollisia.
unsafe impl ShmPlain for Row {}
```

Rakentaminen ja liittäminen:

- `required_byte_len(cap)` palauttaa tarkat tavumäärän.
- `init_in_slice` alustaa rakenteen kirjoitettavissa olevan viipaleen sisällä.
- `unsafe init_raw` alustaa rakenteen alkuperäisen kartoitusosoitteen päällä.
- `unsafe attach_raw` ja `unsafe attach_shm` liittyvät jo alustettuun kartoitukseen; `attach_shm` vastaanottaa `hio_trait::ShmRegion`:n.

`ShmSpscRing` tarjoaa metodit `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` ja `cap`. `ShmMpscRing` tarjoaa metodit `try_push`, `try_pop`, `len`, `is_empty` ja `cap`.

SPSC-rengas erottaa tuottajan ja kuluttajan tilat toisistaan, joten se sopii käytettäväksi yhdellä renkaalla kutakin työprosessin PID:tä kohti. MPSC-rengas olettaa tuottajien luottavan toisiinsa: jos tuottaja kaatuu varattuaan `tail`-arvon mutta ennen `slot.turn`:n julkaisemista, kuluttaja pysähtyy tähän keskeneräiseen paikkaan.

`ShmPagedSlab<T: ShmPlain>` allokoi paikkoja kiinteässä ennakko kartoitetussa alueessa ja tarjoaa metodit `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` ja `for_each_live`.

Jos `update`-metodin suljettu funktio synnyttää panicin, paikka palautetaan ennen päivitystä olleeseen `TAG_LIVE`-tilaan, sen sisältöä ei ole kirjoitettu uudelleen ja vanha käsittelytieto pysyy voimassa. Jo allokoitujen paikkojen kohdalla myöhässä tuleva `free` korjaa vahingossa nollatun bittikuvion bitin.

Jos kirjoittaja kaatuu `alloc`- tai `update`-operaation keskellä, kyseinen paikka jää pysyvästi kirjoitustilaan: `free`, `update` ja `try_read_snapshot` epäonnistuvat sille, eikä paikkaa allokoita enää koskaan. Renkaan puolen kaatumisrajat on kuvattu moduulidokumentaatiossa tiedostossa `src/shm_ring.rs`; tämä kohta koskee slab-puolta.

Paikan tila merkitään jollakin seuraavista: `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` tai `TAG_RETIRED`. Kun sukupolvi saavuttaa arvon `SHM_GEN_MAX`, paikka siirtyy pysyvästi eläkkeelle. `ShmHandle` pakkaa sivunumeron, paikanumeron ja sukupolven yhteen sekä tarjoaa metodit `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` ja `from_u64`.

`ShmError` sisältää vaihtoehdot `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` ja `SlabFull`. `ShmSlabHdr` on ulos annettu slab-pään rakenne; paikkarakenteita ei anneta ulos.

## Suorituskykytestien yksityiskohdat

${ ./bench/detail.md }
