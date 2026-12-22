# hio_mesh

Sloj međujedinične komunikacije hio runtimea, namijenjen runtimeu s dijeljenom memorijom i vezanjem niti na jezgre. Za svaki par jezgri održava usmjereni kanal s jednim proizvođačem i jednim potrošačem, za svaku jezgru održava sanduk u koji vanjski proizvođači mogu istovremeno upisivati, te koristi spaveći rub za koordinaciju međujediničnog buđenja.

Na razini iznad kanala i sandučića za primanje pružaju se tri podsustava: `SockDispatcher` raspoređuje nevezane utičnice primljene s poslušničke strane po jezgrama prema opterećenju; `SpawnHub` za svaku jezgru uspostavlja sandućiće za primanje te ih dijeli na radnike i klijente, a `SpawnClient::spawn_on` dostavlja `!Send` buduće zadatke na zadanu jezgru za izvršavanje; `Sharded<T>` za svaku jezgru na zasebnom vlaknu drži instancu `!Send` usluge te pruža ulazne točke za međujezgrene pozive. `Sharded` izravno koristi `SpawnInbox` i utor za buđenje `WakeSlot` unutar svakog dijela, bez prolaska kroz `SpawnHub` ili `WakeMatrix`. Svi ovi putovi prenose isključivo vlasništvo, bez dijeljenja stanja zadataka.

## Ključne značajke

- Lenjivo alocirana usmjerena SPSC matrica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alocira samo `core_cnt²` glava `CachePad<LazySpscRing<T>>`, a nizove slota alocira tek pri prvom zapisu. Neaktivni usmjereni parovi i neiskorišteni dijagonali ne zauzimaju memoriju slota. `CachePad` na x86_64 i aarch64 poravna je na 128 bajtova, pa susjedni usmjereni parovi ne natječu se za redove keša. Matrica je `!Sync`, a `split` izdvaja jedinstveni `CoreEndpoint` po jezgri; krajnje točke su `Send`, ali `!Sync`, čime se osigurava da svaki prsten ima točno jednu nit proizvođača i jednu nit potrošača.
- Segmentirani MPSC sandučić za primanje bez kutija: `MpscInbox<T>` izravno pohranjuje vrijednosti pomoću `hio_queue::MpscSeg<T>`, bez dodjele prije prvog stavljanja u red; pri stabilnom protoku ponovno koristi blokove od 64 utora te zadržava dva rezervna bloka, više ne pakirajući svaku poruku u kutiju. Pri stavljanju u red najprije se izvršava `pending_cnt.fetch_add(1, Release)`, a zatim se upisuje vrijednost, pa ponovna provjera na granici spavanja neće propustiti elemente koji se upravo objavljuju; `try_pop` nakon izvlačenja izvršava `fetch_sub(1, Release)`, a pri nailasku na već rezervirani, neobjavljeni element povlači se umjesto da prazno vrti, dok `trim_spare` omogućuje povrat rezervnih blokova. Ručice proizvođača `MpscPush<'_, T>` i `InboxTx<T>` implementiraju `Sync` kako bi podržale zajedničko pisanje više proizvođača, a `InboxRx<T>` i `MpscInbox` putem jednobajtnog, bezbravnog utora za buđenje `InboxWaker` pružaju `recv_async` i `drain_async` bez ispitivanja.
- Spaveći rub buđenja: `CoreWakeGate<R>` koordinira obje strane s četiri stanja `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, automatski stanje ponovno koristi `hio_queue::SleepGate` i zatvara istu Dekker rubu zajedno s izvršiteljem i drugim hio komponentama. Proizvođač prvo objavi poruku, izvrši `light_barrier` pa pročita stanje; samo uski rub `CORE_SLEEPING -> CORE_PENDING` poziva `RemoteWake` u kernel, tek nakon prihoda pozadinskog sustava postavi `CORE_NOTIFIED`. Proizvođač koji naiđe na `CORE_PENDING` čeka da se taj prevzem utvrdi, ne tretira nedostavljeno preuzimanje kao obaviješteno; kod neuspjelog buđenja vraća rub u `CORE_SLEEPING`, sljedeći proizvođač (ili ponovni poziv pozivača) ponovno pokreće buđenje. Potrošač `prepare_sleep` prvo ulazi u spaveće stanje (ta operacija uključuje ispraznjenje pisane memorije za cijeli proces), zatim ponovno provjerava red, tek kada stvarno nema posla dopušta suspend; nakon povratka sa suspenda poziva `finish_sleep`. `WakeMatrix<R>` za svaku jezgru čuva jedno neovisno kash-linijom poravnano vrata, može se neovisno izgraditi s `new`, ili dijeliti s izvršiteljem `CoreState` putem `new_with_state`.
- Udaljeno izvršavanje `!Send` budućih zadataka: ograničenja za `SpawnClient::spawn_on` glase `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`; okruženje zatvorenice i rezultat moraju biti dostupni među vlaknima, dok buduća zadatak koju zatvorenica konstruira na ciljnoj jezgri može biti `!Send` te može držati `Rc`, `Cell` i `RefCell`. Ciljna jezgra izvršava zatvorenicu nakon što vlakno uđe u `CoreContext` te raspoređuje buduću zadatak pomoću `try_spawn_local`; panik se hvata i pretvara u `MeshError::TaskPanicked`. Rezultat se vraća putem `RemoteJoinHandle<T>`, koji se temelji na `hio_queue::Oneshot` — bezbravnom kanalu s jednom vrijednošću; ciljna jezgra pri objavljivanju rezultata ne zaključava resurse, pa se može čekati na izvornoj jezgri, trećoj jezgri ili vanjskom izvršitelju; odbacivanje ručice samo prekida čekanje, ali ne otkazuje zadatak. Zadatak se prvo stavlja u red, a zatim buši, pa `spawn_on` stoga vraća `(RemoteJoinHandle<T>, Result<()>)`: vanjski rezultat označava samo da zadatak nije stavljen u red, dok unutarnji izvještava o rezultatu buđenja zadatka koji je već stavljen u red. Ako buđenje ne uspije, vraća se `MeshError::WakeFailed`; zadatak i dalje ostaje u sandučiću za primanje, a ručica ostaje valjana. Pozivatelj pomoću `SpawnClient::notify` ponovno pokuša buđenje, a zatim uobičajeno čeka rezultat putem ručice, bez ponovne dostave i bez gubitka rezultata.
- Simetrični kontejner s dijeljenjem: `Sharded<T>` za svaku jezgru na zasebnom vlaknu konstruira instancu `!Send` usluge, dok `invoke_on` / `invoke_on_all` / `map_reduce` obavljaju međujezgrene pozive i prikupljaju rezultate, a `stop` prvo ispražni zadatke, zatim ih redom oslobađa. `invoke_on` šalje samo jedno buđenje: nakon što zadatak upiše u `SpawnInbox` tog dijela, korijenski bušitelj samog dijela istodobno označava ciljani budući zadatak i buši petlju; petlja dijela i signal zaustavljanja dijele isti interni bezbravni utor za buđenje `WakeSlot`, a pri zamjeni starog bušitelja stara se kutija samo veže na popis umirovljenih te se oslobađa tek nakon uništenja utora. Ulaženje je podijeljeno u tri razine: `start_with` pokreće sustav s parametrom jedinice, `start_with_arg` prima parametre za svaku jezgru, a `start_with_enter` nakon uspostavljanja pokretača instalira zaštitnika ulaska koji uz radno vlakno ostaje do izlaska i nadopunjuje `init` te sve pozive; `start_with_enter_tick` omogućuje izvršitelju dijela da nastavi koristiti vremensku skalu pozivatelja. `core_cnt`, `stop` i `stop_blocking` redom upituju broj dijelova te asinkrono ili sinkrono zatvaranje.
- Raspoređivanje utičnica: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksira broj jezgara, kapacitet prstena, matricu buđenja i strategiju odabira, dok `split` svakoj jezgri daje `SockCorePort`, zajednički `Arc<CoreLoadTable>` i `Arc<WakeMatrix<R>>`. `CoreLoadTable` za svaku jezgru sadrži `AtomicU32` poravnanu na granicu spremničkog retka; `SelectPolicy::PowerOfTwo` provodi samo dva opuštena čitanja i u konstantnom vremenu bira cilj, `RoundRobin` koristi privatni pokazivač po portu, a `LeastLoaded` provodi linearno pretraživanje; izvor slučajnosti je `fastrand::Rng`, a sjeme zadaje pozivatelj. Pri svakom raspoređivanju `OwnedConnGuard::acquire` prvo rezervira ciljani utor opterećenja; ako je prsten pun, operacija je otkazana ili je sustav zatvoren, automatski se vraća pri uništavanju omotača. Ciljna jezgra putem `try_recv_from` ili `drain_inbox` dobiva `AdoptedSock<S>`; dok utičnica postoji, broj opterećenja ostaje, a nakon oslobađanja zaštitnika broj na toj jezgri smanjuje se za jedan te se vraća na nulu ako nema drugih veza. `dispatch_to` izravno dostavlja na zadanu jezgru, a `try_recv_envelope_from` vraća `SockEnvelope<S>` sa zaštitnikom; `new_from_remote_li` izravno stvara raspoređivač koristeći ručice buđenja za svaku jezgru, dok `load_table` / `wake_gate` / `has_pending` omogućuju radnim vlaknima upit stanja.

## Raspored datoteka

- `src/lib.rs`: deklaracije modula, korijen crate-a ponovno izvoz, crate-dokumentacija i globalna lint ograničenja.
- `src/error.rs`: granice neuspjeha `MeshError`-a i pseudonim `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i po-jezgre krajnje točke `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i rukometnačka proizvođača `MpscPush`.
- `src/wake.rs`: spaveći rub s četiri stanja `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` i `RemoteJoinHandle` temeljen na `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>`, simetrični kontejner s dijeljenjem, koji obuhvaća sandučiće za primanje, utor za buđenje, rukovanje pokretanjem, signale zaustavljanja i životni ciklus radnih vlakana za svaki dio; donja granica steka radnog vlakana ista je kao u vrijeme izvršavanja.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: potpuni demo udaljenog izvršavanja `!Send` future-a i distribucije soketa po jezgri.

## Korištenje i sučelje

Sljedeći potpuni pokretljiv primjer odgovara `examples/spawn_dispatch.rs`:

```rust
//! Pokretanje `!Send` futurea na radnoj jezgri i distribucija soketa između jezgri mesha.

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

/// Prima udaljeno izvedene radne jezgre.
const SPAWN_CORE: usize = 0;

/// Broj soketa predan distributericu.
const CONN_CNT: usize = 16;

/// Broj jezgri koje distributeric pokriva.
const CORE_CNT: usize = 3;

/// Kapacitet prstena: svaki distribuirani socket se može smjestiti, bez poništavanja zbog punog reda.
const RING_CAP: usize = CONN_CNT;

/// Budžet poslova i zadataka po ciklusu radne niti.
const BUDGET: usize = 32;

/// Simulirani linearni socket: nije `Copy`, pa se pri distribuciji seli kao pravi deskriptor.
struct MockUnboundSock {
  /// Jedinstveni identifikator umjesto deskriptora datoteke.
  fd_id: usize,
}

/// Deterministička adresa suprotnog kraja izvedena iz identifikatora soketa.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Ručka buđenja poduprijeti bezgraničnim redom.
///
/// Buđenje emitirano između ponovne provjere i suspenda spavanja ostaje u redu, pa
/// radna nit ne blokira na već zadanom obavijesti.
#[derive(Clone)]
struct ParkWake {
  /// Probuditi suspenziranu radnu nit.
  tx: Sender<()>,
}

impl ParkWake {
  /// Stvoriti primajuću stranu i odgovarajuću ručku koje radna nit drži.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Stvoriti ručku za jezgru koja se nikada ne suspendira.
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

/// Lokalni buđenje za oslobađanje suspenderane niti koja čeka zadatak.
struct ThreadWake {
  /// Nit blokirana u `block_on`.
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

/// Pokretati `fut` do kraja na pozivačkoj niti.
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

/// Za jednu jezgru isprazniti izvedene poslove i lokalne zadatke, dok `stop` ne bude postavljen.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` prvo izvrši uređene poslove, zatim pod punom preprekom spavećeg vrata
    // ponovno provjeri sanduk i lokalni red, tek tada dopušta suspend.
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

/// Pokreni `!Send` future na `SPAWN_CORE` i čekaj rezultat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Unutarnji rezultat izvještava o rezultatu buđenja zadatka koji je već stavljen u red; čak i ako je potrebno ponovno pokušati buđenje, ručica ostaje valjana.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dvije lokalne varijable `Rc<Cell>` čine taj future `!Send`; obje se
      // stvaraju i koriste isključivo na radnoj jezgri, nikad na pozivačkoj niti.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Osloboditi suspendiranu radnu nit, kako bi petlja primijetila signal zaustavljanja.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribuirati simulirane sokete s PowerOfTwo slučajnim odabirom i provjeriti oslobađanje opterećenja.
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

  // Jezgra 0 služi kao primaocu: svaki socket se odabere
  // PowerOfTwo strategijom i pomakne se usmjerenim prstenom ciljane jezgre.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Svaki port isprazni sokete namijenjene svojoj jezgri.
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

  // Odbacivanje prihvaćenih soketa oslobađa sve čuvare i vraća tablicu opterećenja na nulu.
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

## Kontekst dizajna

Međujedinična komunikacija ima dva uobičajena pristupa: dijeljenje jedne globalne redice ili izgradnja neovisnih kanala za svaki par jezgri. Djeljeni red zahtijeva globalnu sinkronizaciju, što s više jezgri postaje sve opterećenije; neovisni kanali ograničavaju natjecanje na par jezgri, ali memorija slotova za `core_cnt²` prstenova može daleko premašiti stvarni promet. `hio_mesh` zadržava bez-zaključavanja prirodu neovisnih kanala, ali odgađa alokaciju slotova do prvog pisanja: fiksni troškovi su samo `core_cnt²` glava prstena i `core_cnt` vrata buđenja, stvarni trošak raste s aktivnim usmjerenim parovima. Neaktivni parovi jezgri ni ne alokaju slotove, ni ne stvaraju natjecanje kash-linija.

Dizajn spavećeg ruba projektiran je na asimetriju troškova na obje strane. Proizvođač za svaku poruku izvodi samo jedan `light_barrier` i jedno čitanje stanja, cilj `CORE_RUNNING` ili `CORE_NOTIFIED` ne pokreće pozive sustava; potrošač pri svakom suspendu izvodi samo jedan `heavy_barrier` i zatvara prozor izgubljene obavijesti ponovnom provjerom redice nakon ulaska u spaveće stanje. Samo proizvođač koji preuzima iz `CORE_SLEEPING` u `CORE_PENDING` poziva pozadinsko buđenje, tek nakon prihoda pozadinskog sustava objavi `CORE_NOTIFIED`; kod neuspjeha vrati se u `CORE_SLEEPING`, obavijest sljedećeg proizvođača ponovno pokreće to buđenje. Proizvođač koji naiđe na `CORE_PENDING` u tijeku preuzimanja čeka da se utvrdi prije odluke, pa ne postoji rub gdje se „preuzeto ali nikad dostavljeno" tretira kao obaviješteno. Vrata se po jezgri popunjavaju u neovisne kash-linije, obavijest jednog proizvođača ne poništava spaveće stanje susjednih jezgri.

Plasiranje soketa koristi kvadratni slučajan odabir: svaki put se očituju samo opušteni brojači dviju jezgri i bira lakša, bez globalne brave i bez atomske fotografske snimke svih jezgri. Brojači u `CoreLoadTable` su neovisni; rezultat odabira je samo smjernica za plasiranje, a ne točka sinkronizacije. Stvarnu točnost jamči `OwnedConnGuard` – prepunjeni prsten, opoziv i zatvaranje svi točno opozivaju jedno zauimanje pri raspadu omotnice. Stanje odabirača ostaje s portom na lokalnoj jezgri; `PowerOfTwo` i `RoundRobin` su konstantnog vremena, a `LeastLoaded` linijski pregled.
