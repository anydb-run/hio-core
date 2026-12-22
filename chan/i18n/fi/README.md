# hio_chan

hio-kanavakirjasto: sama lukollonvapaa jonoydin tarjoaa sekä estäviä että asynkronisia päätepisteitä.

Kanaavan luonnissa määritetään staattinen tyyppi, ja päätepisteet voidaan kääntää suuntaa nollakopioinnilla. Pysähdys- ja herätysodotuspisteet on kiinnitetty joko futureen tai kutsujan pinopariskeluun, ja tavallinen lähettys ja vastaanotto eivät varaa kerrosmuistia.

## Suorituskykyarviointi

${ ./bench.md }

## Keskeiset ominaisuudet

- Pinokiinnitty odotuspisteet: `SingleWait` on upoitettu kanavaydymen sisään, `WaitNode` toimii suoraan `RecvFut`:n ja `SendFut`:n kenttänä, asynkroninen pysähdys ja estävä pysähdys käyttävät samaa tilakonetta, ja odotuspolku ei laadita.
- Staattinen tyyppi: `spsc`, `mpsc`, `mpmc` valitaan käännösaikana jonon toteutustavalle, tuotannon ja kulutuksen kantaluvulle sekä odotusrekisterille; `Single` ja `Multi` osoittavat, voidaan kahva kloonoitu ja jaettu säienvälisesti.
- Estävät ja asynkroniset päätepisteet yhteensopivat: neljä rakennusyhdistelmää kattavat estävän lähetyksen ja vastaanoton, asynkronisen lähetyksen ja vastaanoton sekä sekalaisten yhdistelmät; `into_async` ja `into_blocking` siirtävät ydimen omistajuutta suoraan, eivät kopioi dataa.
- Yhdessä atomisessa luku–muutaus–siirrossa toteutettava kertakanava: `oneshot` määrittää ydimen omistajan lähettäjän ja vastaanottajan omilla lopetuskennuillaan, valmiiksi suoritettu kierros ei vaadi atomiopeita vastaanottajalla; `OneshotPool` uudelleenkäyttää ydintä välttääkseen toistuvat allokaatiot.
- Sulkeilmoitus: `NullQueue` ei kuljeta viestejä, vaan ilmoittaa ainoastaan, että kaikki lähettäjät on suljettu; `CloseHandle` voidaan kloonata, ja viimeisen kahvan vapautumisessa tai eksplisiittisessä `close`:ssa herätetään vastaanottaja.
- Kompakti odotusryhmä: `WaitGroup` paketoi odotusbittien, vartien määrän ja omistajalaskurin yhteen 64-bittiseen atomisuuksiin, `guard` ja vartin purkaminen suorittavat kerran atomi-päivityksen; `InlineWaitGroup` voi upottaa suoraan.
- Reititysprimiivit: `Select` kirjaa bittikartalla saapumistapahtumat korkeintaan 64 kanavalle ja liittää ylivuotokenttiä tarpeen mukaan, tukee synkronia ja asynkronia odotusta; kun aktiiviset slotit ovat saman tyyppisiä, koko kierroskannaus suoritetaan monomorfisha funktiossa. `TypedSelect` lukittaa vastaanottajan tyypin allekirjoituksessa, ajoajassa se käyttää `Select`in samaa pyöröreititystä, ja tyyppiparametrit hylkäävät vain heterogeeniset vastaanottajat käännösaikana; `Multiplex` tyhjentää homogeeniset kanavat kanavakohtaisella painolla.
- Samatyöskentelykanavat: `*_local_async` palauttaa `!Send`-päätepisteet, kääntäjä takaa, että molemmat päätepisteet pysyvät samassa säieessä, joten ydin sulkee kaikki ydinten väliset herätysaitaukset.
- Valitse herätysprotokolla alustan ja kapasiteetin mukaan: risteävien säikeiden päätepisteiden rakentamisessa protokolla määräytyy `barrier::light_barrier_free()`-funktion ja kapasiteetin perusteella. Linuxissa on rekisteröity nopeutettu `membarrier`, ja Windowsissa suuren kapasiteetin ja rajoittamattomien päätepisteiden yhteydessä käytetään epäsymmetristä protokollaa, jossa kuumalla polulla ei käytetä laitteistoaitoja ja pysäköity puoli suorittaa yhden prosessitason päivityksen. Pienellä kapasiteetilla (`cap <= ASYNC_SC_MAX_BOUND`, 256) ja muilla alustoilla säilytetään symmetrinen SC, ks. `shared::async_sc_bounded`.
- Valinnainen ajonaikaan integrointi: `rt`-ominaisuuden aktivoiminen tuottaa saman ytimen herätyksen 0-atomisella LIFO-jonoon, aikakierros palauttaa 4 KB aikakierroksen, ja 1 Hz -kide siivoo segmentoidun jonon tyhjät liitot.

## Ominaisuuden porttaus

- Oletuskoonti (ei ominaisuuksia): kanavat, estävät ja asynkroniset päätepisteet, reititys, odotusryhmät, kertakäyttökanavat ja sulkuilmoitus
- `rt` (ei oletus): ottaa käyttöön [hio_exec](https://docs.rs/hio_exec); lisää asynkronisille päätepisteille `send_timeout`- ja `recv_timeout`-menetelmät sekä `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ja UI-herätysportin
- `spin-stats` (ei oletus): säiekohtaiset valitsinlaskurit (`spin_stat::Stats`, `take` ja `record_*`) ja välittää `hio_queue/spin-stats`-laskenta; reititin tallentaa säiekohtaisesti luukujen tutkimiskerrat; kun ominaisuus on oletusarvoisesti poissa, laskentakustannus on nolla

`rt`-moduuli on sisäinen `pub(crate)`-moduuli, eikä sitä paljasteta ulospäin; aktivoituna se vie ainoastaan `TrimSpare`:n crate-jurta. UI-herätysportti viedään `ui_wake`-moduulin ja `ChanUiGate`:n kautta.

Asynkroniset päätepisteet eivät riipu `rt`:stä: `send`, `recv` tuottavat nollalaaditut futuret, `send_with_timer`, `recv_with_timer` hyväksyvät kielin ajastetut futuret.

## Tiedostorakenne

- `src/lib.rs`: moduulideklaraatiot, päätepisteiden ja virhetyyppien uudelleenviennit, sekä `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` yhtenäiset traitit.
- `src/error.rs`: Kanaavien operaatioiden ja aikakierrosten virhetyypit.
- `src/block_tx.rs`: Estävä lähetyspäätepiste `Tx`, `MTx` ja `WeakTx`.
- `src/block_rx.rs`: Estävä vastaanotuspäätepiste `Rx`, `MRx`, `WeakRx` ja iteratorinäkymät.
- `src/async_tx.rs`: Asynkroninen lähetyspäätepiste `AsyncTx`, `MAsyncTx` ja nollalaaditut lähetyss futuret `SendFut`.
- `src/async_rx.rs`: Asynkroninen vastaanotuspäätepiste `AsyncRx`, `MAsyncRx` ja nollalaaditut vastaanotuss futuret `RecvFut`.
- `src/local.rs`: Samatyöskentelyn päätepisteet `LocalTx`, `LocalRx` ja `!Send` futuret `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Yksi lähettäjä, yksi vastaanottaja -rakentaja, sekä `Ring`, `One`, `Seg` tyyppialiaseet.
- `src/mpsc.rs`: usean tuottajan yhden kuluttajan konstruktorit sekä `Ring`, `One`, `Seg`, `SegFifo` ja `Null`-tyyppialiasit.
- `src/mpmc.rs`: usean tuottajan usean kuluttajan konstruktorit sekä `Ring`, `One`, `Seg`, `SegFifo` ja `Null`-tyyppialiasit.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` staattiset tyypindefiniot.
- `src/shared.rs`: `ChanShared` ydin, jossa 128 tavun välimuistin rivi eristää jonon ja kylmän viitelaskurin.
- `src/wait/`: odotusrekisteri `WaitReg`, estojuurus `BlockNode`, asynkroninen juurus `WaitNode`, joka voidaan kiinnittää tulevaisuuteen, sekä inline `SingleWait`.
- `src/wait_multi.rs`: Monen odottajan rekisteri `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ja `SelectRx`, mukaan lukien asynkroniset sisäänpääsykojat ja lohkopaikkatoteutukset.
- `src/typed.rs`: `Select`in saman tyyppinen kuori `TypedSelect` ja `TypedToken`, jotka lukittavat vastaanottajan käännösaikassa tyyppiparametreilla.
- `src/sel_state.rs`: `Select`:n ja `Multiplex`:n yhteinen lukollonvapaa saapumiskartta ja odotustila.
- `src/mux.rs`: Painotettu batch-tyhjennyksen `Multiplex`, `Mux` ja `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Kertakanavat `OneshotTx`, `OneshotRx` ja ydinpooli `OneshotPool`.
- `src/null.rs`: Nollapuskuri sulkeilmoitusjono `NullQueue` ja `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ja `WaitGuard`.
- `src/stream.rs`: Ajastuskilpailun apurit ja uudelleenkäytettävät `AsyncStream`, `AsyncSink` pyyntötila.
- `src/rt.rs`: `rt`-ominaisuuden alainen sisäinen moduuli, joka tarjoaa `TrimSpare`:n ja tyhjien lohkojen palautuskipaukset; ainoastaan `TrimSpare` viedään crate-jurta.
- `src/ui_wake.rs`: `rt`-ominaisuuden alainen yksireunan UI:n herätysportti `ChanUiGate`, joka käyttää uudelleen [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs):n `SleepGate`-portaalia.
- `src/spin_stat.rs`: `spin-stats`-ominaisuuden säiekohtainen valitsinlaskentamoduuli (`Stats`, `take` ja `record_*`).
- `examples/basic.rs`: Estävä valinta ja estävästä asynkroniseen muuntamisen täydessä esitelmä.
- `examples/typed_select.rs`: Samatyyppisten kanavien `TypedSelect` estävä valinta esitelmä.
- `examples/mem_audit.rs`: Laskee tyhjien kanavien pysyvä muistinkäyttö ja raportoi allokaatiotapahtumat kolmessa osassa: rakennettu, yhden viestin lähetetty ja tyhjennetty.

## Käyttö ja rajapinnat

Seuraava täysi esimerkki vastaa `examples/basic.rs`:tä:

```rust
//! Demoo hio_chan, jossa estävät ja asynkroniset päätepisteet yhdistellään, Select-valinta ja rt-aikakierrokset.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Estävä MPSC ja säienvälinen monikanava-Select.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Estävä tuottaja -> asynkroninen hio_exec-vastaanottaja, 4 KB aikakierros aikakierros.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Esitys tulostaa kaksi riviä: `blocking select received: ["alpha", "beta"]` (järjestys riippuu kahden tuottajan säieiden järjestyksestä) ja `hybrid async value: 42`. Toinen osuus vaatii `rt`-ominaisuuden aktivoimista.

### Rakentajat

`hio_chan::spsc`, `mpsc`, `mpmc` viennille seuraavat funktiot:

- `bounded_block(cap)`: raja rengas, estävä lähetyspäätepiste ja estävä vastaanotuspäätepiste.
- `bounded_async(cap)`: raja rengas, asynkroninen lähetyspäätepiste ja asynkroninen vastaanotuspäätepiste.
- `bounded_block_async(cap)`: raja rengas, estävä lähetyspäätepiste ja asynkroninen vastaanotuspäätepiste.
- `bounded_async_block(cap)`: raja rengas, asynkroninen lähetyspäätepiste ja estävä vastaanotuspäätepiste.
- `one_block()`, `one_async()`: kapasiteetti 1 vuoronottajono.
- `unbounded_block()`, `unbounded_async()`: rajoittamaton segmentoitu jono.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: rajoittamattoman segmentoidun jonon globaali FIFO-muoto (`SegFifo`), lipunumero varmistaa vastaanottojärjestyksen kaikille lähettäjille sekä kahvan säienvälisen siirron jälkeenkin, hinta on, että useat lähettäjät jakavat saman lipunumerorivin. `mpmc` ja `mpsc` molemmat tarjoavat.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` ja `mpsc` samatyöskentelykanavat, palauttavat `LocalTx` ja `LocalRx`.
- `mpsc` ja `mpmc` tarjoavat lisäksi `null_block()`, `null_async()`: sulkeilmoituskanavat, palauttavat `CloseHandle` ja vastaanotuspäätepiste.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ja `new::<F, S, R>()`: rakentaa liittymiä mukautetusta `Flavor`ista; `build_sc` pakottaa kummankin päässä herätysprotokollan.

Rakennimet palauttavat liittymäparien aliasit: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ja `AsyncBlockPair<F>`; `spsc` ja `mpsc` tarjoavat lisäksi saman säteen `LocalPair<F>`:n.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ja `mpsc::unbounded_local_async()` `Seg` on säiekohtaisesti jaettu rajoittamaton jono: saman tuottajasäieen lähetykset ovat tiukasti FIFO, eri tuottajien välillä järjestystä ei taata. Jako perustuu säieeseen eikä lähetyskahvaan, joten kun `MTx` tai `MAsyncTx` kahva siirretään toiseen säieeseen, kyseisen kahvan aiemmat viestit saattavat tulla vastaan myöhemmin kuin uuden säieen lähettämät. Jos tarvitsee säilyttää yhden kahvan järjestyksen säienvälisen siirron jälkeen, pitää kahvan lähettää pysyvästi samassa säieessä tai synkronoida lähetykset erikseen.

Jos tarvitsee globaalin järjestyksen, käytä `mpsc::unbounded_block_fifo()` tai `mpsc::unbounded_async_fifo()` (`SegFifo`): se pitää yhden lipun ketjun, vastaanottaja näkee kaikkien tuottajien viestit lähetyksessä, kahvan säienvälinen siirto ei häiritse järjestystä; hinta on, että useat tuottajat taistelevat samaa lipunumeron välimuistin riviä, ja läpimeno laskee tuottajamäärän kasvaessa. Jos läpimeno on ensisijainen ja riippuu vain yksittäisen säieen sisäisestä järjestyksestä, käytä oletus `Seg`.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` `Seg` on samoin säiekohtaisesti jaettu: 16 erillistä `MpmcSeg` kaistaa, jotka kunkin käsittelee useat tuottajat ja kuluttajat, kuluttajat pyörivät kaistojen välillä. Saman tuottajasäieen sisällä FIFO, eri tuottajien välillä järjestystä ei; kahvan säienvälisen siirron vaikutus on sama kuin `mpsc`:ssä. Jos tarvitsee yhden kahvan säienvälistä järjestystä tai globaalin lipunumeron järjestystä, käytä `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), se palauttaa yhden `tail`/`head` ketjun, hinta on, että kaikki säieet taistelevat samaa lipunumeron riviä.

Oletus `Seg` 16 kaistaa asennetaan tarvittaessa, jokainen tallentaa vain 1 / 2 varaliitosta, tyhjien kanavien pysyvä muistinkäyttö on noin 1,2 KB (MPSC) ja 0,9 KB (MPMC), yksittäinen kaista `SegFifo` noin 2,0 KB ja 1,4 KB (`u64` kuorma). Käyttämättömät kaistat eivät allokoivi viestiliitoksia, jokainen tuottajakaista aloittaa kuoren ja ensimmäisen liiton vain ensimmäisellä lähetyksellä (`u64`:llä kuori 512 tavua, liitos 2072 / 1024 tavua); kuluttaja skannaa `used` bittikartalla, yksittäinen tuottaja korkealla numeroidulla kaistalla tarkistaa vain yhden. Kun kanavia on paljon ja lähetys säieitä vähän, valitse `Ring` tai `SegFifo`.

### Estävät päätepisteet

`Tx` ja `MTx` tarjoavat `try_send`, `send`, `send_timeout`, `send_batch` ja `send_batch_vec`; `Rx` ja `MRx` tarjoavat `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` ja `iter`.

Molemmat päät tarjoavat `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` tilakyselyt, `into_async` muuntaa asynkroniseksi päätepisteeksi. `MTx`, `MRx` `downgrade` tuottaa `WeakTx`, `WeakRx`, heikot kahvat eivät pidennä kanavan elinikää.

### Asynkroniset päätepisteet

`AsyncTx`, `MAsyncTx`, `AsyncRx` ja `MAsyncRx` tarjoavat `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` sekä `send_with_timer` ja `recv_with_timer`. Kun `rt` on aktivoitu, saatavilla on myös `send_timeout`, `recv_timeout`, `bind_ui_wake` ja `register_reclaim`. `MAsyncTx`:n ja `MAsyncRx`:n `downgrade` tuottaa `WeakAsyncTx`:n ja `WeakAsyncRx`:n; heikot kohdistimet eivät pidentä kanavan elinikää.

`AsyncTx` ja `AsyncRx` käyttävät yhden odottajan rekisteriä; `send`, `recv` sekä niiden aikastetut variantit ottavat yksinoikeudella lainaksi `&mut self`, joten samalla päätepisteellä voi olla vain yksi odottava future. `MAsyncTx` ja `MAsyncRx` käyttävät useiden odottajien rekisteriä ja ottavat edelleen lainaksi `&self`, joten odotukset voivat tapahtua rinnakkain.

`AsyncStream` ja `AsyncSink` ottavat rakennettaessa yksinoikeudella lainaksi vastaavasti `AsyncRx`:n ja `AsyncTx`:n (`new(&mut rx)`, `new(&mut tx)`), ja tallentavat future-tilan pollauksen yli, jotta select-sykli voi toistaa lähetys- ja vastaanotto-pollaukset.

### Samatyöskentelykanavat

Kun molemmat päätepisteet käytetään samassa säieessä, herätysprotokollan aitaukset ovat vain kustannus. `spsc::bounded_local_async`, `mpsc::bounded_local_async` ja vastaavat rakentajat palauttavat `LocalTx`, `LocalRx`, jonka `PhantomData<Rc<()>>` tekee päätepisteestä ja `send`, `recv` synnyttämistä futuresta `!Send`, kääntäjä hylkää säienvälisen siirron, ydin välttää `sc_fence`, `light_barrier` ja pysähtymisaitaukset.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Samassa säieessä voi lähettää ja vastaanottaa ei-estävänä, vuoroteltaessa ei pysähdy koskaan.
tx.try_send(1).expect("on vapaata");
assert_eq!(rx.try_recv().expect("jonossa"), 1);

// Kun rengas on täynnä, send-futurit rekisteröi herätyksen ja odottaa saman säieen vastapuolen poistoa jonosta.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` tarjoaa `try_send`, `send`, `try_send_batch` ja tilakyselyt, `LocalRx` tarjoaa `try_recv`, `recv`, `try_recv_batch` ja tilakyselyt. `mpsc` `LocalTx` voidaan kloonata samassa säieessä, `spsc` ei voi kloonoitu.

Samatyöskentelypäätepisteet eivät tarjoa estävää lähettys-vastaanottoa, `into_blocking`, heikkokahvoja, `Select` rekisteröintiä eikä `register_reclaim`:ä: nämä rajapinnat antavat ydin toiseen säieeseen tai tuovat säienvälisen rajan, mikä ristitekee aitauksetonta esiehtoa.

### Herätysprotokollat

Säiteiden välisillä päätepisteillä on kaksi reittiä Dekker-reunan sulkemiseksi; rakennettaessa valitaan alustan ja kapasiteetin perusteella toinen (`shared::async_sc` / `shared::async_sc_bounded`). Estävät ja asynkroniset päätepisteet noudattavat samaa sääntöä; vain sekarakenteessa estävä päätepiste kiinnitetään epäsymmetriseen reittiin:

- Asymmetrinen: kuumapolkua tuottaja tekee vain `light_barrier`, Linuxissa rekisteröity `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (tai Windows) se on `compiler_fence`, eli nolla laitteistoaitsaa viestiä kohti; pysähtymispuoli maksaa yhden prosessin tason `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetrinen SC: molemmat puolet suorittavat yhden `fence(SeqCst)` julkaisuun ja detekointiin välissä, noin 7,5 ns viestiä kohti, mutta pysähtymiseen ei tarvita prosessin tason päivitystä.

Epäsymmetrinen ratkaisu säästää kaksi aitaa jokaista viestiä kohden, ja kustannus syntyy vain, kun pysäköintiä todella tapahtuu. Kun pysäköinti on harvinaista, se on nopeampi (suorituskykyskenaarioissa −25% −44%), mutta tiheän pysäköinnin vallitessa se onkin 1.5–1.6 kertaa hitaampi (kapasiteetin 1 pingpong-muodossa). Rajattujen päätepisteiden oletus on siis: `cap <= ASYNC_SC_MAX_BOUND` (256) käyttää SC:tä, kun taas `cap > 256` ja rajattomat päätepisteet käyttävät alustan oletusarvoista epäsymmetristä protokollaa; `Multiplex` valitsee kunkin virran puolen sen oman kapasiteetin mukaan. Skenaarioissa `chan/rt_*_park` on `_asym`-vertailurivi ja skenaarioissa `chan/rt_*_b100` `_sc`-vertailurivi, ja `./tool/benchGuard.js` vartioi tämän säännön kumpaakin päätä niiden mediaanisuhteiden avulla.

### Valinnat

`Select::new(mode)` luo valitsimen, ja `add` palauttaa `Result<usize, SelectError>`, onnistuessa mukana kolon numero; `remove` peruuttaa rekisteröinnin ja `active_cnt` laskee rekisteröidyt kanavat. Sama vastaanottopäätepiste voi olla valitsimessa enintään yhdessä kolossa; yhden odottajan (SPSC/MPSC) vastaanottopäätepisteeseen voidaan kerrallaan sitoa vain yksi valitsin. Jos jompikumpi rajoite rikotaan, palautetaan `SelectError::AlreadySelected` ja aiempi sitoumus säilyy. Usean odottajan (MPMC) vastaanottopäätepisteen voivat jakaa useat valitsimet. Valitsimeen voidaan rekisteröidä enintään `sel_state::SLOT_CAP` koloa; ylityksen yhteydessä `add` palauttaa `SelectError::Full`. Hylätty `add` ei muuta valmiusbittejä, ja rekisteröinnin kustannus ei riipu rekisteröityjen kanavien määrästä.

Estävä odotus käyttää `try_select`, `select`, `select_timeout`; asynkroninen odotus käyttää `select_async`, `select_with_timer`, `select_timeout_async` `rt` alla käyttää aikakierroksen uudelleen. `SelectMode` `Rr`, `Rand`, `Bias` määrää useiden kanavan samanaikaisen valmiuden skannausjärjestyksen.

`SelectToken::slot_idx` lukee paikan numeron, `recv` noutaa viestin vastaavan vastaanottajan; tokenin purkaminen ilman käyttöä vapauttaa esivarauksen.

`state` palauttaa valitsimen ja kanavien yhteisen `sel_state::SelState`-olion. Muut säikeet voivat käyttää sitä odotustilan tarkkailuun (`is_waiting_sc`), koska valitsin itse ei ylitä säierajoja.

Kun usean vastaanottimen tyypit ovat samat, voidaan käyttää `TypedSelect`-tyyppiä: se kiinnittää vastaanottimen tyypin merkintään ja toimii ajonaikaisesti `SelectMode::Rr`-tilassa olevana `Select`-objektina; luukut, bittimaskit, saman tyyppinen skannaus ja herätysprotokolla ovat täysin samat. Tyyppiparametri estää vain eri tyyppiset vastaanottimet käännösaikana. Rajapinta on sama kuin `Select`:ssä: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt`:n ollessa käytössä myös `select_timeout_async`. `TypedToken::slot_idx` antaa luukun, ja `recv(&R)` noutaa viestin.

Seuraava demoo vastaa `examples/typed_select.rs`:

```rust
//! Esimerkki tyypiltään kiinteän `TypedSelect`-olion käytöstä samantyylisillä kanavilla.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` luo homogeenisen monivirta-multiplexeeri, `bounded_tx`, `bounded_tx_with_weight` kytketään lähetyspäätepisteitä ja palauttavat `MTx`. Estävä tyhjennys käyttää `try_recv`, `recv`, `recv_timeout`, asynkroninen tyhjennys käyttää `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` alla käyttää aikakierroksen uudelleen. Jokainen kanaava tyhjennetään enintään painonsa verran viestejä kierrosta kohti, `DEFAULT_WEIGHT` on 128.

### Kertakanavat

`oneshot::channel()` palauttaa `(OneshotTx, OneshotRx)`. Lähetinpään `send(self, val)`-menetelmä voidaan kutsua vain kerran; vastaanottinpää käyttää `try_recv`, `recv` ja `recv_timeout`-menetelmiä estävään lukemiseen, tai se voidaan käyttää suoraan `Future`-tyyppinä tai odottaa asynkronisesti `recv_with_timer`-menetelmällä. Kun `rt` on otettu käyttöön, tarjolla ovat lisäksi `recv_timeout_async` ja `bind_ui_wake`.

`OneshotPool::new(cap)` välimuististaa enintään `cap` ydintä, `channel()` ottaa ja palauttaa valmiina, seuraavat pyynnöt käyttävät ensisijaisesti välimuistiydintä.

### Sulkeilmoitus

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` palauttavat `CloseHandle` ja vastaanotuspäätepiste.

`CloseHandle`-olion voi kloonata; `tx_cnt` palauttaa jäljellä olevien kahvojen määrän, ja `close` kuluttaa eksplisiittisesti nykyisen kahvan. Lähetyspuolen kahvan `is_closed` ilmoittaa, ovatko kaikki vastaanottopäätepisteet jo poistuneet. Kun viimeinen kahva vapautuu, vastaanottopuolen `recv` palauttaa sulkemisvirheen.

### Odotusryhmä

`WaitGroup::new`, `with_data` ja `with_threshold` luovat odotusryhmiä; `guard` tuottaa `WaitGuard`-suojan, jonka tuhoaminen vähentää laskuria yhdellä; `set_threshold` säätää herätyskynnystä dynaamisesti; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` ja `wait_async` tarkastelevat tilaa ja odottavat. Kun `rt` on otettu käyttöön, tarjolla on lisäksi `bind_ui_wake`.

`InlineWaitGroup` käyttää vakiotyyppiparametrina kynnysarvoa, tarjoaa `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, voidaan upottaa rakenneisoon.

### Muistimittaus

`examples/mem_audit.rs` asettaa laskentaallokointia, tulostaa jokaiselle kanavatyypille kolme tarkkaa kerrosallokaatiotapahtumaa: rakennettu, yhden viestin lähetetty ja tyhjennetty yhä pidetty varaliitot.

```sh
cargo run -p hio_chan --example mem_audit
```

Uloitukset tulostetaan erikseen `size_of`:lla. Rajatut renkaat ja viestiliitot ovat pääosin kerrosmuistia, kahvat ja jaetut kaistat ovat pääosin upoitettuja.

### Yhtenäiset operaatiot ja virheet

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` mahdollistavat generiikkakoodin yhtenäisen käsittelyn samatyyppisten päätepisteiden.

Virheet jaetaan operaation mukaan: `TrySendErr`:llä on variantit `Full` ja `Closed`, `SendErr` tarkoittaa, että kaikki vastaanottimet on suljettu, `SendTimeoutErr`:llä on variantit `Timeout` ja `Closed`, `TryRecvErr`:llä on variantit `Empty` ja `Closed`, `RecvErr` tarkoittaa, että kaikki lähettimet on suljettu, `RecvTimeoutErr`:llä on variantit `Timeout` ja `Closed`. Kaikista lähetysvirheistä viesti voidaan noutaa metodilla `into_inner`.

## Suorituskyvyn arviointin yksityiskohdat

${ ./bench/detail.md }
