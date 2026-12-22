# hio_mesh

hio-ajonaikakomponentin ydinten välinen viestintäkerros, tarkoitettu muistia jakaville moniydin- ja lankaan sidottuja ajonaikaympäristöjä varten. Se ylläpitää kullekin ydinparille suunnattua yhden tuottajan ja yhden kuluttajan kanavaa, kullekin ydylle ulkoisten tuottajien rinnakkaiskirjoituksia varten inboxin sekä unen reunaa, joilla koordinoitaa ydinten välistä herättämistä.

Kanavien ja vastaanottolaatikoiden yläpuolelle on toteutettu kolme alijärjestelmää: `SockDispatcher` jakaa kuuntelupäässä vastaanotetut sitomattomat sokkelit kuormituksen perusteella ytimille; `SpawnHub` luo ydinkohtaiset vastaanottolaatikot ja jakaa ne työntekijäksi ja asiakkaaksi, ja `SpawnClient::spawn_on` toimittaa `!Send`-futuren määritetylle ytimelle suoritettavaksi; `Sharded<T>` pitää jokaisella ytimellä omalla dedikoitulla säikeellä yhtä `!Send`-palvelun instanssia ja tarjoaa ydinten välisiä kutsupisteitä. `Sharded` käyttää suoraan kunkin fragmentin sisäisiä `SpawnInbox`-ja herätyspaikkoja `WakeSlot` ilman `SpawnHub`- tai `WakeMatrix`-välittämistä. Näillä reiteillä siirretään vain omistusoikeutta, tehtävän tilaa ei jaeta.

## Ydintoiminnot

- Joutena allokoitu suunnattu SPSC-matriisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokoii vain `core_cnt²` kpl `CachePad<LazySpscRing<T>>`-otsikoita, ja sarkasslotit allokoitiin vasta ensimmäisessä kirjoituksessa. Ei-viestivä suunnatut parit ja käyttämättömät diagonaalit eivät vie slot-muistia. `CachePad` on suorittu 128 tavun alignointiin x86_64:llä ja aarch64:llä, joten naapuruksiset suunnatut parit eivät kilpaile cachepiireistä. Matriisi on `!Sync`, ja `split` eristää jokaiselle ydinkulle ainutlaatuisen `CoreEndpoint`-pään; pää on `Send` mutta `!Sync`, mikä takaa, että jokaisella sarkas-kanavaa täsmälleen yksi tuottajaisie ja yksi kuluttajaisie.
- Segmentoidut laatikottomat MPSC-vastaanottolaatikot: `MpscInbox<T>` tallentaa arvot suoraan `hio_queue::MpscSeg<T>`-rakenteeseen. Ensimmäisen jonoon lisäämisen jälkeen muistia ei varata etukäteen; vakaa kuormitus käyttää 64 paikan lohkoja uudelleen ja pitää kaksi lohkoa varalla, joten yksittäisille viesteille ei enää luoda laatikoita. Jonoon lisäämisen yhteydessä ensin suoritetaan `pending_cnt.fetch_add(1, Release)` ja vasta sen jälkeen arvo kirjoitetaan, jolloin nukkumisen reunalla tehtävä uudelleentarkistus ei missaa julkaistavaa alkiota. `try_pop` vähentää laskuria yhdellä `fetch_sub(1, Release)` poiston jälkeen; jos kohtaamassa on paikan varannut mutta julkaistamaton alkio, toiminta siirtyy taaksepäin sen sijaan että pyöritys jatkuisi tyhjinä. `trim_spare` voi palauttaa varalohkot. Tuottajakäsittelyt `MpscPush<'_, T>` ja `InboxTx<T>` toteuttavat `Sync`-rajapinnan, jolloin useat tuottajat voivat jakaa kirjoitusoikeutta. `InboxRx<T>` ja `MpscInbox` tarjoavat nollatarkistuksella toimivan `recv_async`- ja `drain_async`-toiminnon yhden bytin lukottoman herätyspaikan `InboxWaker` avulla.
- Unteilän herätys: `CoreWakeGate<R>` koordinoi kummankin puolen neljällä tilalla: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` ja `CORE_NOTIFIED`. Tilakone käyttää uudelleen `hio_queue::SleepGate`:tä ja sulkee saman Dekkerin reunan suorittimen ja muiden hio-komponenttien kanssa. Tuottaja julkaistaan ensin viestin, suorittaa `light_barrier`:n ja lukee tilan; vain `CORE_SLEEPING -> CORE_PENDING`-reuna kutsuu `RemoteWake`:n ydinohjelmaan, ja vasta kun backend on hyväksynyt, tila asetetaan `CORE_NOTIFIED`:ksi. Tuottaja, joka törmää `CORE_PENDING`:iin, odottaa tämän varauksen valmistumista eikä pidä toimittamatonta varausta ilmoitettuna; jos herätys epäonnistuu, reuna palautetaan `CORE_SLEEPING`:iin, ja seuraava tuottaja (kutsujan uudelleenyritys) käynnistää herätyksen uudelleen. Kuluttajan `prepare_sleep` siirtyy ensin unitilaan (operaatio sisältää prosessin kirjoituspenkaan tyhjennäksen), sitten uudelleentarkistaa jonon, ja vain kun varmasti ei ole työtä, sallii pysähtymisen; pysähtymisen palautumisen jälkeen kutsutaan `finish_sleep`. `WakeMatrix<R>` tallentaa kullekin ydylle erillisen välimuistirivivalinnaisen portin, joka voidaan luoda itsenäisesti `new`:llä tai jaetaan suorittimen `CoreState`:n kanssa `new_with_state`:lla.
- `!Send`-futuren etäsuoritus: `SpawnClient::spawn_on`-funktion rajoitteet ovat `F: AsyncFnOnce() -> T + Send + 'static` ja `T: Send + 'static`. Sulkeuman ympäristön ja tuloksen on oltava säikeiden välillä siirrettäviä; kohteena olevassa ytimessä rakennettu future voi olla `!Send` ja pitää sisällään esimerkiksi `Rc`-, `Cell`- tai `RefCell`-tyyppisiä arvoja. Kohdeydin suorittaa sulkeuman vasta kun säie on siirtynyt `CoreContext`-ympäristöön, ja ajoittaa futuren `try_spawn_local`-funktiolla; panikit käsitellään ja muunnetaan `MeshError::TaskPanicked`-virheeksi. Tulos palautetaan `RemoteJoinHandle<T>`-käsittelyn kautta. Käsittely perustuu `hio_queue::Oneshot`-lukottomaan yhden arvon kanavaan: kohdeydin julkaisee tuloksen lukimatta resursseja, ja odotusta voi tehdä alkuperäisessä ytimessä, kolmannessa ytimessä tai ulkoisessa suorittimessa. Käsittelyn hylkääminen poistaa ainoastaan odotuksen mutta ei peruuta tehtävää. Tehtävä lisätään ensin jonoon ja herätetään vasta sen jälkeen, jolloin `spawn_on` palauttaa arvon `(RemoteJoinHandle<T>, Result<()>)`: uloin taso ilmaisee vain, ettei tehtävää ole saatu lisättyä jonoon, ja sisäinen taso ilmoittaa jo lisätyn tehtävän herätystuloksen. Herätyksen epäonnistuessa palautetaan `MeshError::WakeFailed`; tehtävä on edelleen vastaanottolaatikossa ja käsittely on voimassa. Kutsuja voi yrittää herätystä uudelleen `SpawnClient::notify`-funktiolla ja odottaa sitten normaalisti käsittelyltä tulosta – tehtävää ei tarvitse toimittaa uudelleen eikä tulosta menetä.
- Symmetrinen fragmentointikonttaineri: `Sharded<T>` luo jokaiselle ytimelle omalle dedikoitulle säikeelleen yhden `!Send`-palvelun instanssin. `invoke_on` / `invoke_on_all` / `map_reduce` suorittavat ydinten väliset kutsut ja kokoavat tulokset, ja `stop` tyhjentää ensin tehtävät ja purkaa instanssit yksi kerrallaan. `invoke_on` lähettää vain yhden herätyksen: kun tehtävä kirjoitetaan kyseisen fragmentin `SpawnInbox`-vastaanottolaatikkoon, fragmentin oma juuriherättäjä merkitsee samalla kohde-futuren ja herättää kierron. Fragmentin kierto ja pysäytysmerkki käyttävät samaa sisäistä lukotonta herätyspaikkaa `WakeSlot`; vanhaa herättäjää korvattaessa se siirretään vain eläkkeelle jääneiden listalle ja vapautetaan vasta kun paikka tuhotaan. Käynnistyspisteitä on kolme tasoa: `start_with` käynnistää yksikköparametrilla, `start_with_arg` ottaa vastaan ydinkohtaiset parametrin, ja `start_with_enter` asentaa kuljettimeen perustuvan sisäänkäyntisuojan, joka säilyy työsäieen loppuun asti ja kattaa `init`-toiminnon sekä kaikki kutsut; `start_with_enter_tick` saa fragmentin suorittimen käyttämään kutsujan suoritusympäristön ajastimen aikayksikköä. `core_cnt`, `stop` ja `stop_blocking` kysyvät vastaavasti fragmenttien lukumäärän ja toteuttavat asynkronisen tai synkronisen sulkemisen.
- Soketinhakotus: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` kiinnittää ydinten määrän, rengaskapasiteetin, herätysmatriisin ja valintastrategian; `split` palauttaa jokaiselle ydintelle yhden `SockCorePort`in, yhteisen `Arc<CoreLoadTable>`n ja `Arc<WakeMatrix<R>>`n. `CoreLoadTable` sisältää jokaiselle ydintelle välimuistiriviin tasattun `AtomicU32`:n; `SelectPolicy::PowerOfTwo` tekee vain kaksi löysää lukua ja valitsee kohteen vakioajassa, `RoundRobin` käyttää portin yksityistä kursoria, ja `LeastLoaded` tekee lineaarisen haku; satunnaislähde on `fastrand::Rng`, siemen antaa kutsuva. Jokaisessa hakotuksessa `OwnedConnGuard::acquire` varaa ensin kohteen kuormausaukon; kun rengas täyttyy, peruutetaan tai suljetaan, varaus kumoutuu automaattisesti kun kuori puretaan. Kohdeydin hakee `AdoptedSock<S>`n `try_recv_from`:lla tai `drain_inbox`:lla; kuorman laskuri pysyy voimassa soketin elinkaaren ajan, ja kun vartija vapautetaan, kyseisen ydin laskuri pienenee yhdellä ja palautetaan nollaan, jos muita yhteyksiä ei ole. `dispatch_to` toimittaa suoraan määrättyyn ydinyyn, ja `try_recv_envelope_from` hakee vartioituun `SockEnvelope<S>`n; `new_from_remote_li` rakentaa hakotuksen suoraan ydinluittomista herätyskahvaista, ja `load_table` / `wake_gate` / `has_pending` ovat työskentelykielenteille saatavilla.

## Tiedostojen rakenne

- `src/lib.rs`: moduulien julistukset, crate-juuren uudelleenjulkaisut, crate-tason dokumentaatio ja globaalit lint-rajoitukset.
- `src/error.rs`: `MeshError`-virhevariantit ja `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` ja ydinkohtainen pää `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ja tuottajakäsittely `MpscPush`.
- `src/wake.rs`: `CoreWakeGate`:n neljän tilan reunat ja `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ja `hio_queue::Oneshot`:hin perustuva `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` symmetrinen osiointikonteeri, joka sisältää osiokohtaisten postilaatikkojen, herätysaukojen, käynnistykäsittelyn, pysäytysmerkin ja työskentelykielenten elinkaaren; työskentelykielenten pinojen alaraja vastaa ajonaiikan pinoja.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ja `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send`-futureiden etäsuorituksen ja ydinkohtaisen socket-hajautuksen kattava esitelmä.

## Käyttö ja rajapinnat

Seuraava täysin ajettava esimerkki vastaa tiedostoa `examples/spawn_dispatch.rs`:

```rust
//! Suorita `!Send`-future työydylle ja jaa pistorasiaita meshin ydinten välillä.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// Vastaanota etäsuoritettu työydin.
const SPAWN_CORE: usize = 0;

/// Jätettävien pistorasioiden lukumäärä jakelijalle.
const CONN_CNT: usize = 16;

/// Jakelijan kattama ydinten lukumäärä.
const CORE_CNT: usize = 3;

/// Rengaskapasiteetti: jokainen jaettu pistorasia mahtuu, eikä täyden jonon vuoksi tapahdu palautuksia.
const RING_CAP: usize = CONN_CNT;

/// Työlankaa kohta käsiteltävien työhakemusten ja tehtävien budjetti jokaisella kierroksella.
const BUDGET: usize = 32;

/// Simuloitu lineaarinen pistorasia: ei ole `Copy`, joten se siirretään jakelussa kuten oikea deskriptori.
struct MockUnboundSock {
  /// Tiedostodeskriptorin tilalla oleva yksilöllinen tunniste.
  fd_id: usize,
}

/// Pistorasian tunnisteesta johdettu deterministinen vastapuolen osoite.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Rajaamatonta kanavaa tukeva herätyskahva.
///
/// Herätys, joka lähetetään unen uudelleentarkistuksen ja pysähtymisen välillä, jää jonoon, joten
/// työydin ei esty johtuneesta ilmoituksesta.
#[derive(Clone)]
struct ParkWake {
  /// Herättää pysähtynyt työydin.
  tx: Sender<()>,
}

impl ParkWake {
  /// Luo työydin säilyttämän vastaanottopään ja vastaavan kahvan.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Luo kahvan ydylle, joka ei koskaan pysäy.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Paikanomainen tehtävän herättäjä odotussydintä varten.
struct ThreadWake {
  /// `block_on`:ssä estetty lanka.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Ajoita `fut`-futura kutsujalankalla suoritusvalmiuteen.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Tyhjennä yhden ydylle jaetut työhakemukset ja paikalliset tehtävät kunnes `stop`-lippu asetetaan.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` suorittaa ensin jonotetut työhakemukset ja sitten unen portin
    // alla uudelleentarkistaa inboxin ja paikallisen jonon, ja vasta sitten sallii pysähtymisen.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// Suorita `!Send`-future `SPAWN_CORE`:llä ja odota tulosta.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Sisempi taso raportoi jonoon lisätyn tehtävän herätystuloksen; herätyksen uusimista vaadittaankin kahva on edelleen voimassa.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Kaksi `Rc<Cell>`-paikanomaista muuttujaa tekee futeren `!Send`-muotoiseksi; molemmat ovat vain
      // luoduja ja käytettyjä työydylle, koskaan kutsujalankalla.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Vapauta pysähtynyt työydin, jotta sen silmukka havaitsee pysäytyslipun.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Jaa simuloitua pistorasiaa kaksoistodennäköisyydellä ja tarkista kuormauksen vapautuminen.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Ydin 0 toimii vastaanottajana: jokainen pistorasia valitaan kaksoistodennäköisyydellä
  // -strategialla ja siirretään kohdeydin suunnatun renkaan kautta.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Jokainen portti tyhjennää omalle ydylle lähetetyt pistorasiat.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Vastaanotettujen pistorasioiden hylkäys vapauttaa kaikki vartijat ja nollaa kuormauspöydän.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Suunnittelutausta

Ydinten välisten viestinnän yleisiä lähestymistapoja on kaksi: globaalin jonon jakaminen tai kullekin ydinparille luodaan erillinen kanava. Globaali jono vaatii globaalia synkronointia, ja ydinten kasvaessa kilpaileminen kiihtyy. Erilliset kanavat rajoittavat kilpailun yhden ydinparin välille, mutta `core_cnt²` rengaskanavan slotien muistitarve voi ylittää todellisen viestinnän määrän merkittävästi. `hio_mesh` säilyttää erillisten kanavien lukottoman luonteen ja siirtää samalla slotien allokaation ensimmäiseen kirjoitukseen: kiinteä kustannus on vain `core_cnt²` rengaskanavan päätä ja `core_cnt` herätysporttia, ja todellinen kustannus kasvaa aktiivisten suuntautuneiden parien mukaan. Tyhjät ydinparit eivät allokoia slotteja eikä synny välimuistirivien kilpailua.

Unteilän muotoilu huomioi kummankin puolen kustannusten epäsymmetrian. Tuottaja suorittaa viestiä kohden vain yhden `light_barrier`-operaation ja yhden tilan lukutapahtuman. `CORE_RUNNING`- tai `CORE_NOTIFIED`-tarkoitetut eivät synny järjestelmäkäyttöä; kuluttaja suorittaa pysähtymistä kohden vain yhden `heavy_barrier`-operaation ja sulkee unen tilaan siirtymisen jälkeisen jonon uudelleentarkistuksella heikon herätyksen ikkunan. Vain `CORE_SLEEPING`:stä `CORE_PENDING`:iin varaavan tuottajan kutsuu backendin herätyksen, ja vasta kun backend on hyväksynyt, julkaistaan `CORE_NOTIFIED`. Epäonnistumisen tapauksessa palataan `CORE_SLEEPING`:iin, ja seuraavan tuottajan ilmoitus käynnistää herätyksen uudelleen. `CORE_PENDING`-tilassa varaamassa oleva tuottaja odottaa varauksen lopullista varmistumista ennen päätöstä, joten ei voi syntyä tilannetta, jossa "varattu mutta koskaan toimitamaton" reuna tulkittaisiin ilmoitettuna. Portti täytetään ydintä kohti erilliseen välimuistiriviin, joten tuottajan ilmoitus ei invalidoi viereisen ydinten unen tilaa.

Socketin sijoitus käyttää toisen asteen satunnaista valintaa: jokaisella kertaa luetaan vain kahden ydintä rentoja laskureita ja valitaan kevyempi, ei vaadi globaalia lukkoa eikä kaikkien ydinten atomikopiota. `CoreLoadTable`-laskurit ovat kukin itsenäisiä, ja valintatulos on vain sijoitussuositus, ei synkronointipiste; todellinen oikeellisuus takaa `OwnedConnGuard`, ja sarkastäytyminen, peruutus ja sulkeminen kumoavat yhden varaamisen täsmällisesti envelopeen purkautuessa. Valitsin tila jää porttiin paikalliselle ydinkulle, `PowerOfTwo` ja `RoundRobin` ovat vakioaikaisia, ja `LeastLoaded` on lineaarinen skannaus.
