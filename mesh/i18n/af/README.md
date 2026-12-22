# hio_mesh

Die tuis-kern-kommunikasielaag van hio se runtime, gerig op gedeelde-geheue-multikern- en draad-gebondelde runtymes. Dit onderhou 'n gerigte enkel-produkter-enkel-verbruiker-kanaal per kernpaar, 'n inkasser per kern waar eksterne produsente concurrently kan skryf, en gebruik slaap-rande om tuis-kern-ontwakings te koördineer.

Bo-oor die kanaal en inkassie word drie substelsels verskaf: `SockDispatcher` verdeel die ongekoppelde sokkels wat aan die luisterkant ontvang word, volgens die las oor die kerne; `SpawnHub` stig inkassies per kern en verdeel hulle in `worker` en `client`; `SpawnClient::spawn_on` stel `!Send`-futures op die aangeduide kern uit; `Sharded<T>` hou vir elke kern 'n `!Send`-diensinstansie op 'n toegewyde draad en verskaf toegangspunte vir oproepe oor kerne heen. `Sharded` gebruik direk die `SpawnInbox` en ontwaaksleuf `WakeSlot` binne elke segment, sonder om `SpawnHub` of `WakeMatrix` te gebruik. Hierdie paaie dra slegs eienaarskap oor en deel nie taakstatus nie.

## Kernkenmerke

- Versuimlingsgedeelde gerigte SPSC-matriks: `MeshSpscMatrix::new(core_cnt, ring_cap)` toeken slegs `core_cnt²` `CachePad<LazySpscRing<T>>`-koppe; die sleuteltegels word slegs by die eerste skrywing toegewen. Gerigte pare wat nie kommunikeer nie en ongebruikte diagonalë beslaan geen sleuteltelem geheue nie. `CachePad` word op x86_64 en aarch64 in 128-byt lynge uitgelyn, sodat aangrensende gerigte pare nie om gheugte-lyne veg nie. Die matriks is `!Sync`; `split` skeur per kern 'n unieke `CoreEndpoint` uit; die eindpunte is `Send` maar `!Sync`, wat verseker dat elke ring slegs een produksieur-draad en een konsumpsieur-draad het.
- Gesegmenteerde, on-ingepakte MPSC-inkassie: `MpscInbox<T>` bewaar waardes direk met `hio_queue::MpscSeg<T>`. Geen toewysing word gedoen voor die eerste inskakeling nie; onder stabiele verkeer word 64-leu blok-blokke hergebruik met twee reserweblokke behou, sodat boodskappe nie meer per boodskap ingepak hoef te word nie. Byskrywing skee `pending_cnt.fetch_add(1, Release)` uit en skryf dan die waarde; herondersoeke by die slaaprand mis nie elemente wat tans gepubliseer word nie. `try_pop` voer `fetch_sub(1, Release)` uit nadat dit 'n element onttrek het, en trek terug in plaas van om te draai wanneer dit 'n reeds besette maar nog nie gepubliseerde element teëkom; `trim_spare` kan reserweblokke teruggee. Die produsentehandvatsels `MpscPush<'_, T>` en `InboxTx<T>` implementeer `Sync` om gedeelde skryfwerk deur verskeie produsente te ondersteun, terwyl `InboxRx<T>` en `MpscInbox` nul-pollende `recv_async` en `drain_async` bied via die enkelfaset-sleutellose wekingsleuf `InboxWaker`.
- Slaap-rand-ontwekking: `CoreWakeGate<R>` koördineer beide kante met vier toestande – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; die toestandsmasjien hergebruik `hio_queue::SleepGate` en sluit dieselfde Dekker-rand toe as die uitvoerder en ander hio-komponente. Die produsent publiseer eers die boodskap, voer dan `light_barrier` uit en lees die toestand; slegs die smale `CORE_SLEEPING -> CORE_PENDING`-rand roep `RemoteWake` aan om in die kern te gaan, en die backend stel `CORE_NOTIFIED` slegs na aanvaarding. 'n Produsent wat in `CORE_PENDING` bots, wag tot dié aanvaarding besluit, en beskou nie 'n onbeheerde aanvaarding as kennisgegee nie; mislukte ontwekking stuur die rand terug na `CORE_SLEEPING`, en die volgende produsent (of die aanroeper se herversoek) begin die ontwekking weer. Die verbruiker `prepare_sleep` gaan eers in slaapplek (hierdie operasie verfris outomaties die skryfbuffer oor die hele prosess), dan heronderzoek hy die ry; slegs as werklik geen werk daar is nie, word opskorting toegelaat; na terugkeer van die opskorting word `finish_sleep` geroep. `WakeMatrix<R>` bewaar per kern 'n onafhanklike, cache-lyn-gealigneerde poort; 'n onafhanklike toestand kan met `new` geskep word, of `new_with_state` kan die uitvoerder se `CoreState` deel.
- Verre-uitvoering van `!Send`-future: die beperkings van `SpawnClient::spawn_on` is `F: AsyncFnOnce() -> T + Send + 'static` en `T: Send + 'static`; die sluitomgewing en uitvoer moet oor draadjes deurgee word. Die future wat die sluiting binne die teikenker bou, kan `!Send` wees en kan `Rc`, `Cell`, `RefCell` hou. Die teikenker voer die sluiting uit nadat die draad in `CoreContext` ingestap het, en skeduleer die future met `try_spawn_local`; panics word gegryp en omgeskakel na `MeshError::TaskPanicked`. Die resultaat word via `RemoteJoinHandle<T>` teruggegee, wat gebaseer is op `hio_queue::Oneshot` se sluitelose enkelwaarde-kanaal; die teikenker vergrendel nie wanneer dit die resultaat publiseer nie, en wag kan in die oorspronklike ker, 'n derde ker of 'n eksterne uitvoerder geskied. Die handvat weggooi los slegs die wagting, kanselleer nie die taak nie. Die taak word eerst in die koeie geplaas en dan opgewek; `spawn_on` gee daarom `(RemoteJoinHandle<T>, Result<()>)` terug: die buitelae dui slegs aan dat die taak nie in die koeie geplaas is nie, en die binnekantelae rapporteer die opwakresultaat van die reeds ingeskuilde taak. By 'n mislukte opwakting word `MeshError::WakeFailed` teruggegee; die taak is steeds in die inkassie, die handvat bly geldig, die aanroeper probeer met `SpawnClient::notify` om weer op te wek en wag dan soos gewoonlik op die handvat vir die resultaat, sonder om herhaaldelik te lewer, en die resultaat gaan nie verloor nie.
- Simmetriese gesnyde houers: `Sharded<T>` bou vir elke ker 'n `!Send`-diensinstansie op 'n wydedingdraad; `invoke_on` / `invoke_on_all` / `map_reduce` roep oor kerre aan en versamel die resultate; `stop` leeg eers die taken uit en herwin dan een voor een. `invoke_on` stuur slegs een opwakting: nadat die taak in die sny se `SpawnInbox` geskryf is, merk die sny se eie wortelopwekker die teiken-Future gelyktydig en wek die lus op. Die snylus en die stopteken deel dieselfde interne sluitelose opwakslot `WakeSlot`; by die vervanging van die ou opwekker word die ou doos slegs aan die aftrede-lynlys vasgehaak en slegs vrygestel wanneer die slot gedekonstrueer word. Aansporingsingange is in drie vlakke: `start_with` begin met 'n eenheidsparameter, `start_with_arg` aanvaar per-ker parameters, `start_with_enter` installeer na die aansturing se vestiging 'n ingangswagter wat saam met die werksdraad tot onttrekking lewen en `init` en alle aanroepe dek; `start_with_enter_tick` laat die snyuitvoerder die aanroeper se tydraam-timer-tikke gebruik. `core_cnt`, `stop` en `stop_blocking` query die snytelling en asinkron of sinkroon afsluiting onderskeidelik.
- Soketaandeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` vestig die kertelling, ringkapasiteit, opwakmatriks en keusestrategie; `split` lewer vir elke ker 'n `SockCorePort`, 'n gedeelde `Arc<CoreLoadTable>` en `Arc<WakeMatrix<R>>`. `CoreLoadTable` is per ker 'n geherslyn-uitgelikte `AtomicU32`; `SelectPolicy::PowerOfTwo` doen slegs twee verslape lees en kies die teiken in konstante tyd, `RoundRobin` gebruik 'n portprivaat cursor, `LeastLoaded` maak 'n lineêre skandeer; die toevallige bron is `fastrand::Rng`, die saad word deur die aanroeper verskaf. Elke aandeling word eers deur `OwnedConnGuard::acquire` se besetting van die teikenlasvak behanseld; by ringvol, kansellasie of afsluiting word dit outomaties teruggedraai saam met die omhulsel se dekonstruksie. Die teikenker verkry `AdoptedSock<S>` via `try_recv_from` of `drain_inbox`; die lastelling bly gehandhaam terwyl die soket lewendig is, en nadat die wagter vrygestel is, word daardie ker se telling met een verminder, sonder ander verbindings keer dit na nul terug. `dispatch_to` lewer direk aan die spesifieke ker af, `try_recv_envelope_from` herwin 'n `SockEnvelope<S>` met wagter; `new_from_remote_li` bou 'n aansteller direk met per-ker opwakhandwate, en `load_table` / `wake_gate` / `has_pending` word aan werksdraadse queries ter beskikking gestel.

## Lêer-uitleg

- `src/lib.rs`: moduleverklarings, crate-wortel-heruitvoere, crate-vlak-dokumentasie en globale lint-beperkings.
- `src/error.rs`: `MeshError` se verskeie misluk-aksies en die `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` en die per-kern eindpunt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` en die produksieur-handvat `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` se vier-toestand-rand en `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` en die op `hio_queue::Oneshot` gebaseerde `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` simmetriese gesnyde houers, met per-sny inkassie, opwakslot, opstart-handdruk, stopteken en werksdraadlewendigheid; die werksdraad se stapelondergrens is met die tydraam in ooreenkoms.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` en `SelectPolicy`.
- `examples/spawn_dispatch.rs`: volledige demonstrasie van verre-uitvoering van `!Send`-toekoms en per-kern sokkelverdeling.

## Gebruik en interfasie

Die volgende volledig loopbare voorbeeld het ooreen met `examples/spawn_dispatch.rs`:

```rust
//! Voer 'n `!Send`-toekoms op 'n werkkern uit en versprei sokkels tussen die mesh se kerne.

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

/// Ontvang 'n afstand-afgeleide werkkern.
const SPAWN_CORE: usize = 0;

/// Aantal sokkels wat aan die verseerder oorgedra word.
const CONN_CNT: usize = 16;

/// Aantal kerne wat deur die verseerder gedek word.
const CORE_CNT: usize = 3;

/// Ring-kapasiteit: elke verseerde sokkel kan akkomodeer word sonder dat 'n volle ry teruggaan.
const RING_CAP: usize = CONN_CNT;

/// Begroting van werk en take wat die werkdraad per rondte verwerk.
const BUDGET: usize = 32;

/// Simulasie van 'n lineêre sokkel: nie `Copy` nie, dus word dit by verseering soos 'n werklike deskriptor verplaas.
struct MockUnboundSock {
  /// 'n Unieke identifikator ter vervanging van 'n lêerdeskriptor.
  fd_id: usize,
}

/// Deterministiese teikendomrei wat uit die sokkel-identifikator afgelei word.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 'n Ontwekkingshandvat wat deur 'n onbegrensde kanaal ondersteun word.
///
/// Ontwakings wat tussen die slaap-herondersoek en die opskorting uitgestuur word, bly in die ry, dus
/// die werkdraad sal nie op 'n reeds plaasgevonde kennisgewing blokkeer nie.
#[derive(Clone)]
struct ParkWake {
  /// Wek 'n opgeskortte werkdraad op.
  tx: Sender<()>,
}

impl ParkWake {
  /// Skep die ontvangkant wat die werkdraad hou en die ooreenkomsende handvat.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Skep 'n handvat vir 'n kern wat nooit opskort nie.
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

/// Lokale taak-ontwekker wat die wag van 'n opgeskortte draad ontbind.
struct ThreadWake {
  /// 'n Draad wat op `block_on` geblokkeer is.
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

/// Dryf `fut` op die aanroeper-draad voort totdat dit voltooi is.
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

/// Dreineer afgeleide werk en lokale take vir 'n enkele kern totdat `stop` gevestig is.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` voer eers die wagtake uit, dan onder die slaappoort se volle sper
    // heronderzoek dit die inkasser en die lokale ry, en eers dan word opskorting toegelaat.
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

/// Voer 'n `!Send`-toekoms op `SPAWN_CORE` uit en wag vir die resultaat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Die binnekantelae resultaat rapporteer die opwakresultaat van die reeds ingeskuilde taak; selfs as opwakting hervat moet word, bly die handvat geldig.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Twee `Rc<Cell>`-lokale veranderlikes maak hierdie toekoms `!Send`; beide word slegs
      // op die werkkern geskep en gebruik, nooit op die aanroeper-draad nie.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Vrylaai die opgeskortte werkdraad sodat sy lus die stop-vlag kan waarnem.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Verseer gesimuleerde sokkels met kwadratiese toevalskeiding en kontroleer las-vrylating.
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

  // Kern 0 dien as akkopter: elke sokkel word deur kwadratiese toeval
  // strategie gekies en via die teikenkern se gerigte ring verplaas.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Elke poort dreineer die sokkels wat na sy eie kern bestemming is.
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

  // Gooi die aangename sokkels weg om alle wagters te vrylaai en die las-tabel na nul te stel.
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

## Ontwerp-agtergrond

Tuis-kern-kommunikasie het twee algemene benaderings: 'n globale ry deel, of onafhanklike kanale vir elke kernpaar opstel. 'n Gedeelde ry vereis globale sinkronisasie – hoe meer kerne, hoe swaarder die stryd; onafhanklike kanale beperk die stryd tot 'n kernpaar, maar die slot-geheue vir `core_cnt²` ringe kan ver bo die werklike kommunikasievolume uitloop. `hio_mesh` bewaar die slotlose aard van onafhanklike kanale en stel slot-toewysing uit tot die eerste skryf: die vaste koste is slegs `core_cnt²` ringkoppe en `core_cnt` ontwekkingspoorte; die werklike koste groei saam met aktiewe gerigte pare. Vrye kernpare wys nie slotte toe nie en veroorsaak ook nie cache-lyn-stryd nie.

Die ontwerp van die slaap-rand is gerig op koste-asimmetrie tussen die twee kante. Die produsent voer per boodskap slegs een `light_barrier` en een toestand-lees uit; 'n teiken in `CORE_RUNNING` of `CORE_NOTIFIED` aktiveer nie 'n stelselaanroep nie; die verbruiker voer per opskorting slegs een `heavy_barrier` uit en gebruik die ry-herondersoek na inslaap om die venster vir verlore ontwakings te sluit. Slegs 'n produsent wat van `CORE_SLEEPING` na `CORE_PENDING` aanvaar, roep die backend-ontwekking aan; `CORE_NOTIFIED` word slegs na backend-aanvaarding gepubliseer; by mislukking word dit teruggestuur na `CORE_SLEEPING`, en latere produsente se kennisgewings begin die ontwekking weer. 'n Produsent wat in 'n in-vlug `CORE_PENDING`-aanvaarding bots, wag tot dit besluit voordat hy beslis, sodat 'n "aangevaar maar nooit gelever nie"-rand nie as kennisgegee beskou word nie. Die poorte vul cache-lyns per kern onafhanklik; een produsent se kennisgewing maak nie 'n buurlig-kern se slaaptostoestand ongeldig nie.

Sokkel-plasing gebruik 'n sekondêre ewekansige keuse: elke keer word slegs twee kerne se ontspanne tellers gelees en die ligter een gekies; geen globale sleutel word benodig nie, en ook geen atomaire momentopname van alle kerne nie. `CoreLoadTable` se tellers is elkeen onafhanklik; die keuse-uitslag is slegs 'n plaasingswenk en nie 'n sinkronisasiepunt nie; werklike korrektheid word deur `OwnedConnGuard` verseker, en ringvol, kansellasie en sluiting rol presies een besetting terug by die konvul se ontbinding. Die selektor se toestand bly saam met die poort op die plaaslike kern; `PowerOfTwo` en `RoundRobin` is konstante tyd, `LeastLoaded` is 'n lineêre deursoek.
