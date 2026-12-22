# hio_mesh

hio darbības laika starp kodolu komunikācijas kārta, paredzēta kopīgas atmiņas daudzkodolu un pavedieniem saistītiem darbības laikiem. Katram kodolu pārim uztur vektorizētu viena ražotāja viena patērētāja kanālu, katram kodolam uztur ienākošo kasti, kurā ārējs ražotājs var vienlaikus rakstīt, un izmanto miega malu starp kodolu pārmodināšanas saskaņošanai.

Pār kanāliem un ienākošajām kastēm tiek sniegtas trīs apakšsistēmas: `SockDispatcher` sadala klausīšanās pusē saņemtos nesasaistītos kontaktus pēc slodzes starp kodoliem; `SpawnHub` pēc koda izveido ienākošas kastes un tās sadala `worker` un `client` komponentēs, `SpawnClient::spawn_on` nosūta `!Send` future izpildīšanai norādītajā kodolā; `Sharded<T>` katram kodolam uz veltītās šķiedras tur `!Send` servisa instanciju un nodrošina starpkodolu izsaukuma ieeju. `Sharded` tieši izmanto katras daļas iekšējo `SpawnInbox` un pamodināšanas slotu `WakeSlot`, neizmantojot `SpawnHub` vai `WakeMatrix`. Šie ceļi tikai pārnēsā īpašumtiesības, nesadalot uzdevuma stāvokli.

## Galvenās īpašības

- Slānīga alokācija orientētajam SPSC matricai: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokē tikai `core_cnt²` galvenes `CachePad<LazySpscRing<T>>`, slotu masīvs tiek alokēts tikai pie pirmā rakstīšanas. Orientētie pāri bez komunikācijas un nenoizmantotā diagonāle neaiziešot slotu atmiņu. `CachePad` platformās x86_64 un aarch64 ir izlīdzināts pēc 128 bajtu, tāpēc blakus esošie orientētie pāri nesabojā viens otra kešrinda. Matrica ir `!Sync`; `split` katram kodolam izdala unikālu `CoreEndpoint`; gala punkts ir `Send`, bet `!Sync`, garantējot, ka katram gredzenam ir tikai viens ražotāja pavediens un viens patērētāja pavediens.
- Segmentēta, neiekvotā MPSC ienākošā kaste: `MpscInbox<T>` tieši saglabā vērtības ar `hio_queue::MpscSeg<T>`, pirms pirmās ievietošanas rindā neizsadala atmiņu, stabilu plūsmu atkārtoti izmanto 64 slotu blokos un tur divus rezerves blokus, vairs neiekvot katru ziņu. Ievietošana rindā vispirms veic `pending_cnt.fetch_add(1, Release)`, tad raksta vērtību; pamodoties no miega pārbaudot, netiks izlaids publicējamie elementi; `try_pop` izņem vērtību un veic `fetch_sub(1, Release)`, saskaroties ar rezervētu bet nepublicētu elementu atkāpjas, nevis tukšgriežas, `trim_spare` var atgriezt rezerves blokus. Producenta rokturis `MpscPush<'_, T>` un `InboxTx<T>` implementē `Sync`, lai atbalstītu vairāku producentu kopīgu rakstīšanu; `InboxRx<T>` un `MpscInbox` ar vienas baites bez slēga pamodināšanas slotu `InboxWaker` nodrošina bez apspiešanas `recv_async` un `drain_async`.
- Miega malas modināšana: `CoreWakeGate<R>` ar četriem stāvokļiem `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` saskaņo abas puses; stāvokļu mašīna atkārtoti izmanto `hio_queue::SleepGate`, noslēdzot to pašu Dekker malu kopā ar izpildītāju un citiem hio komponentiem. Ražotājs vispirms publicē ziņojumu, pēc `light_barrier` izpildes izlasa stāvokli; tikai šauro malu `CORE_SLEEPING -> CORE_PENDING` izsauc `RemoteWake`, lai ienāktu kodolā; aizmugurējā kārta apstiprina, tikai tad tiek iestatīts `CORE_NOTIFIED`. Ražotājs, kurš saskaras ar `CORE_PENDING`, gaida, līdz šī pieprasīšana ir izpildīta; nepiegādzama pieprasīšana netiek uzskatīta par paziņotu. Ja modināšana neizdodas, mala atgriežas uz `CORE_SLEEPING`, un nākamais ražotājs (vai izsauces atkārtojums) atkal uzsāk modināšanu. Patērētāja `prepare_sleep` vispirms pāriet miega stāvoklī (šī darbība pa sevi ietver visa procesa rakstīšanas bufera izsvītrošanu), pēc tam pārbauda rindu; izslēgšana tiek atļauta tikai tad, ja tiešām nav darba; pēc izslēgšanas atgriešanās izsauc `finish_sleep`. `WakeMatrix<R>` katram kodolam saglabā atsevišķu kešrindām saskaņotu vārtu; stāvokli var izveidot neatkarīgi ar `new` vai dalīt izpildītāja `CoreState` ar `new_with_state`.
- Tālpakalpojuma `!Send` future izpildīšana: `SpawnClient::spawn_on` ierobežojumi ir `F: AsyncFnOnce() -> T + Send + 'static` un `T: Send + 'static`; slēgtā vide un izvade ir jāpārnēsā starp šķiedrām, slēgtā mērķa kodolā veidotā future var būt `!Send`, var saturēt `Rc`, `Cell`, `RefCell`. Mērķa kodols izpilda slēgto pēc tam, kad šķiedra ienāk `CoreContext`, un ar `try_spawn_local` plāno future; panic tiek noķemts un pārvērts par `MeshError::TaskPanicked`. Rezultāts tiek atgriezts ar `RemoteJoinHandle<T>`, kas balstīts uz `hio_queue::Oneshot` bez slēga vienvērtīgo kanālu; mērķa kodols, publicējot rezultātu, neizlieto slēgu; gaidīt var sākotnējā kodolā, trešajā kodolā vai ārējā izpildētājā; roktura nometšana tikai atceļ gaidīšanu, neatsauc uzdevumu. Uzdevums vispirms tiek ievietots rindā, tad pamodināts, tāpēc `spawn_on` atgriež `(RemoteJoinHandle<T>, Result<()>)`: ārējais līmenis norāda tikai par neievietošanu rindā, iekšējais līmenis ziņo par ievietotā uzdevuma pamodināšanas rezultātu. Pamodināšanas kļūdas gadījumā atgriež `MeshError::WakeFailed`, uzdevums joprojām ir ienākošajā kastē, rokturis joprojām ir derīgs; saucējs ar `SpawnClient::notify` atkārto pamodināšanu un parasti gaida rokturi, lai iegūtu rezultātu, bez atkārtotas nosūtīšanas, un rezultāts netiks zaudēts.
- Simetriski sadalīts konteiners: `Sharded<T>` katram kodolam uz veltītās šķiedras veido `!Send` servisa instanciju; `invoke_on` / `invoke_on_all` / `map_reduce` veic starpkodolu izsaukumus un sapulce rezultātus; `stop` vispirms iztukšo uzdevumus, tad pa vienam atbrīvo. `invoke_on` sūta tikai vienu pamodinājumu: pēc uzdevuma rakstīšanas šīs daļas `SpawnInbox`, daļas pats saknes pamodinātājs vienlaikus iezīmē mērķa Future un pamodina ciklu; daļas cikls un apstāšanās signāls koplieto to pašu iekšējo bez slēga pamodināšanas slotu `WakeSlot`; mainot veco pamodinātāju, vecais kastes tiek piekarots pensijas sarakstam un atbrīvots pēc slotu dekonstrukcijas. Starta ieejas ir trīs līmeņi: `start_with` startē ar unit parametru, `start_with_arg` pieņem koda parametru, `start_with_enter` pēc draivera izveides instalē ienākšanas sargu, kas ir aktīvs līdz darba šķiedras iziešanai, aptverot `init` un visus izsaukumus; `start_with_enter_tick` ļauj daļas izpildētājam lietot saucēja darbības laika laika skaitītāja soļus. `core_cnt`, `stop` un `stop_blocking` attiecīgi norāda daļu skaitu un veic asinhronu vai sinhronu aizvēršanu.
- Kontaktu sadale: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksē kodolu skaitu, gredzena kapacitāti, pamodināšanas matricu un izvēles politiku; `split` nodod katram kodolam `SockCorePort`, kopīgo `Arc<CoreLoadTable>` un `Arc<WakeMatrix<R>>`. `CoreLoadTable` katram kodolam ir viena kešatmiņas rindas izlīdzināta `AtomicU32`; `SelectPolicy::PowerOfTwo` veic tikai divas relaksētās lasīšanas un konstantā laikā izvēlas mērķi; `RoundRobin` lieto porta privāto kursoru; `LeastLoaded` veic lineāru skenēšanu; nejaukuma avots ir `fastrand::Rng`, sēkla tiek dota no saucēja. Katru reizi, sadalot, vispirms `OwnedConnGuard::acquire` rezervē mērķa slodzes slotu; gredzena piepildījumā, atcelšanā vai aizvēršanā kopā ar aploka dekonstrukciju automātiski atceļ. Mērķa kodols ar `try_recv_from` vai `drain_inbox` saņem `AdoptedSock<S>`; kontakta dzīves laikā slodzes skaitītājs paliek nemainīgs; sarga atbrīvošana samazina šī koda skaitītāju par vienu; bez citām savienotām tiek nullei. `dispatch_to` tieši nosūta norādītajam kodolam; `try_recv_envelope_from` atgriež ar sargu apgādātu `SockEnvelope<S>`; `new_from_remote_li` ar koda pamodināšanas rokturi tieši izveido sadalītāju; `load_table` / `wake_gate` / `has_pending` ir pieejami darba šķiedras jautājumiem.

## Failu izkārtojums

- `src/lib.rs`: moduļu deklarācijas, crate saknes pāreksporti, crate līmeņa dokumentācija un globālās lint noteikumi.
- `src/error.rs`: `MeshError` kļūdu zari un `Result<T>` pseudonīms.
- `src/spsc.rs`: `MeshSpscMatrix` un katra kodola gala punkts `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` un ražotāja uzturētājs `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` četru stāvokļu mala un `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` un uz `hio_queue::Oneshot` balstītais `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` simetrisks daļu konteiners, ietver katra daļas ienākošo kasti, pamodināšanas slotu, starta rokasspēlī, apstāšanās signālu un darba šķiedras dzīves ciklu; darba šķiedras kopas apakšējā robeža sakrīt ar darbības laiku.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` un `SelectPolicy`.
- `examples/spawn_dispatch.rs`: pilns demonstrējums par tāla darbība `!Send` nākotnei un soketu izkliedi pa kodoliem.

## Lietošana un saskarne

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/spawn_dispatch.rs`:

```rust
//! Darba kodolā palaist `!Send` nākotni un sadalīt saistiņas pa tīkla kodoliem.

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

/// Uzņemt attāli veidoto darba kodolu.
const SPAWN_CORE: usize = 0;

/// Saistiņu skaits, kas tiek nodots sadalītājam.
const CONN_CNT: usize = 16;

/// Kodolu skaits, ko sadalītājs aptver.
const CORE_CNT: usize = 3;

/// Riņķa kapacitāte: katra sadalītā saistiņa ietilpst, bez atgriešanas pie pilna rinda.
const RING_CAP: usize = CONN_CNT;

/// Darba pavediena apstrādāto darbu un uzdevumu budžets katrā kārtā.
const BUDGET: usize = 32;

/// Simulāta lineāra saistiņa: nav `Copy`, tāpēc sadalīšanas laikā tā pārvietojas līdzīgi patiesam deskriptoram.
struct MockUnboundSock {
  /// Unikāls identifikators, kas aizstāj faila deskriptoru.
  fd_id: usize,
}

/// Noteikts pretējās puses adrese, kas atvasināta no saistiņas identifikatora.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Modinājuma rokturis, ko atbalsta robežots kanāls.
///
/// Modinājums, kas izsūtīts starp miega pārbaudi un izslēgšanu, paliek rindā, tāpēc
/// darba pavediens nebūvē pār jau notikušo paziņojumu.
#[derive(Clone)]
struct ParkWake {
  /// Modināt jau izslēgtu darba pavedienu.
  tx: Sender<()>,
}

impl ParkWake {
  /// Izveidot darba pavediena turēto saņēmēju un atbilstošo rokturi.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Izveidot rokturi kodolam, kas nekad neizslēdzas.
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

/// Lokālo uzdevumu modinātājs, kas atbrīvo gaidošo pavediena izslēgšanos.
struct ThreadWake {
  /// Pavediens, kas ir bloķēts `block_on`.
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

/// Izpildīt `fut` izsauces pavedienā līdz pabeigšanai.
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

/// Vienam kodolam iztukšot izveidotos darbus un lokālos uzdevumus, kamēr `stop` netiek iestatīts.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` vispirms izpilda rindā esošos darbus, tad miega vārtu pilnajā barjerā
    // pārbauda ienākošo kasti un lokālo rindu, tikai tad atļauj izslēgties.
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

/// Izpildīt `!Send` nākotni `SPAWN_CORE` un gaidīt rezultātu.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Iekšējais rezultāts ziņo par ievietotā uzdevuma pamodināšanas rezultātu; pat ja ir nepieciešams atkārtoti pamodināt, rokturis joprojām ir derīgs.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Divas `Rc<Cell>` lokālās mainīgās padara šo nākotni par `!Send`; abas
      // tiek izveidotas un izmantotas tikai darba kodolā, nekad izsauces pavedienā.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Atbrīvot izslēgto darba pavedienu, lai tā ciklā ievērotu apturēšanas karogu.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Sadalīt simulētās saistiņas ar otraisā pakāpes nejaušās izvēles un pārbaudīt slodzes atbrīvojumu.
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

  // 0. kodols darbojas kā uzņēmējs: katru saistiņu izvēlā
  // ar otraisā pakāpes nejaušo politiku, un tā pārvietojas caur mērķa kodola vektorizēto riņķi.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Katrs ports iztukšo saistiņas, kas nosūtītas uz tā paša kodolu.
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

  // Novārtā palikušo pieņemto saistiņu novēršana atbrīvo visus sargus un atgriež slodzes tabulu uz nulli.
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

## Dizaina pamatojums

Starp kodolu komunikācijā ir divi izplatīti pieejā: viena kopējā globālā rinda vai atsevišķs kanāls katram kodolu pārim. Kopējā rinda prasa globālu sinhronizāciju, un jo vairāk kodolu, jo lielāka ir sacensība; atsevišķi kanāli ierobežo sacensību starp vienu kodolu пару, bet `core_cnt²` riņķu slotu atmiņa var ievērojami pārsniegt patieso komunikācijas apjomu. `hio_mesh` saglabā atsevišķo kanālu bezslēdzes īpašību, vienlaikus slotu sadali atlieto līdz pirmajai rakstīšanai: fiksētie izdevumi ir tikai `core_cnt²` riņķu sākumi un `core_cnt` modinājuma vārti, reālie izdevumi pieaug kopā ar aktīvajiem vektorizētajiem pāriem. Dabājošs kodolu pairs neizdala slotus un nerada kešrindas sacensību.

Miega malas dizains ir vērsts uz abām pusēm neviendabīgu izmaksu. Ražotājs katrā ziņojumā veic tikai vienu `light_barrier` un vienu stāvokļa lasījumu; mērķis `CORE_RUNNING` vai `CORE_NOTIFIED` nesākn sistēmas izsaukumu; patērētājs katrā izslēgšanā veic tikai vienu `heavy_barrier` un, pārejot miega stāvoklī, pārbauda rindu, aizverot zudto modinājuma logu. Tikai ražotājs, kas no `CORE_SLEEPING` pārej uz `CORE_PENDING`, izsauc aizmugurējās kārtas modinājumu; modinājumu publicē `CORE_NOTIFIED` tikai pēc aizmugurējās kārtas apstiprināšanas; kļūdas gadījumā atgriežas uz `CORE_SLEEPING`, un nākamā ražotāja paziņojums atkal uzsāk šo modinājumu. Ražotājs, kurš saskaras ar `CORE_PENDING` ceļā esošo pieprasīšanu, gaida, līdz tā ir izpildīta, pirms pieņem lēmumu, tāpēc nerodas mala, kur «pieprasīts, bet nekad nepiegādāts» tiek uzskatīts par paziņotu. Vārti katram kodolam aizpilda atsevišķu kešrindu, un viens ražotāja paziņojums nepadara kaimiņkodola miega stāvokli nederīgu.

Soketu novietošana izmanto otras pakāpes nejaušu izvēli: katru reizi lasa tikai divu kodolu atslāgtos skaitītājus un izvēlas vieglāko, bez globālās slēgas un bez visiem kodoliem atomārais snapšots. `CoreLoadTable` skaitītāji ir neatkarīgi, un izvēles rezultāts ir tikai novietošanas padoms, nevis sinhronizācijas punkts; patiesā korektība tiek garantēta ar `OwnedConnGuard` – gredzena pilnība, atcelšana un aizvēršana visas reizes precīzi atceļ vienu aizņemtu slotu aploksītes destrucijas laikā. Selektora stāvoklis paliek portā šajā kodolā, `PowerOfTwo` un `RoundRobin` ir konstantā laika, `LeastLoaded` ir lineāra skenēšana.
