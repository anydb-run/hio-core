# hio_mesh

Medjedrska komunikacijska plast hio runtime, namenjena deljenju pomnilnika med jedri in vezanju niti na jedra. Za vsak par jedri vzdržuje usmerjen kanal z enim proizvajalcem in enim potrošnikom, za vsako jedro vzdržuje nabiralnik, v katerega lahko hkrati pišejo zunanji proizvajalci, in z robom spanja usklajuje medjedrsko budenje.

Nad kanali in predalniki za prejem pošiljk ponuja tri podsisteme: `SockDispatcher` razporeja nepovezane vtičnike, sprejete na strani poslušanja, med jedri glede na obremenitev; `SpawnHub` na vsakem jedru ustvari predalnik za prejem in ga razdeli na delavce in odjemalce, `SpawnClient::spawn_on` pa pošlje futureje, ki ne izpolnjujejo meje `!Send`, na določeno jedro za izvedbo; `Sharded<T>` za vsako jedro v lastni nitki hrani instanco storitve, ki ne izpolnjuje meje `!Send`, ter zagotavlja vstopno točko za klice med jedri. `Sharded` neposredno uporablja notranje `SpawnInbox` in režo za prebujanje `WakeSlot` posameznih delov, ne da bi šel prek `SpawnHub` ali `WakeMatrix`. Vse te poti prenašajo le lastništvo in ne delijo stanja opravil.

## Ključne lastnosti

- Leno dodeljena usmerjena matrika SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` dodeli le `core_cnt²` glavic `CachePad<LazySpscRing<T>>`, nizi polj pa se dodelijo šele ob prvem zapisu. Usmerjeni pari, ki ne komunicirajo, in neuporabljene diagonalne police ne porabijo pomnilnika. `CachePad` je na x86_64 in aarch64 poravnan na 128 baitov, s čimer sosednji usmerjeni pari ne delijo iste predpomnilniške vrstice. Matrika je `!Sync`, `split` za vsako jedro izloči edinstveno `CoreEndpoint`; končni točki sta `Send`, a `!Sync`, kar zagotavlja, da ima vsak obroč natanko en navoj proizvajalca in en navoj potrošnika.
- Segmentirani, brezpakirni MPSC vhodni predal: `MpscInbox<T>` vrednosti neposredno shrani kot `hio_queue::MpscSeg<T>`, pred prvo vnosom v vrsto ne porazdeli pomnilnika; pri stabilnem pretoku ponovno uporablja bloke po 64 rež in ohrani dva rezervna bloka, zato posameznih sporočil ne pakira več. Ob vnosu v vrsto najprej izvede `pending_cnt.fetch_add(1, Release)`, nato zapiše vrednost; ponovno preverjanje ob robu spanja ne spregleda elementa, ki se ravno objavlja. `try_pop` po izvzetju izvede `fetch_sub(1, Release)`, ob zaznavi zasedene a še neobjavljene reže upočasni namesto vrtenja v prostem krogu, `trim_spare` pa vrne rezervne bloke. Proizvajalčeska ročaja `MpscPush<'_, T>` in `InboxTx<T>` ustreza `Sync`, da podprita hkratno pisanje več proizvajalcev; `InboxRx<T>` in `MpscInbox` prek enobajtnega brez-zaklepnega budilnega mesta `InboxWaker` omogočita polnjenje brez aktivnih klicev s `recv_async` in `drain_async`.
- Bujenje na robu spanja: `CoreWakeGate<R>` s štirimi stanji `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` usklajuje obe strani; stroj stanj ponovno uporablja `hio_queue::SleepGate` in zapre eno isto Dekkerjevo robo kot izvajalnik in ostali hio komponenti. Proizvajalec najprej objavi sporočilo, po izvedbi `light_barrier` prebere stanje; le ozki rob `CORE_SLEEPING -> CORE_PENDING` sproži klic `RemoteWake` v jedro, šele po odobritvi zadnjega se postavi `CORE_NOTIFIED`. Proizvajalec, ki trči na `CORE_PENDING`, čaka, da se ta prevzem zaključi, in ne bo nezavrsene odložitve obravnaval kot že obveščene; neuspešno zagnanje vrne rob v `CORE_SLEEPING`, naslednji proizvajalec (ali ponovni klic poziva) znova sproži budenje. Potrošnik `prepare_sleep` najprej vstopi v spanje (ta operacija vključuje osvežitev pisnega medpomnilnika celotnega procesa), nato ponovno preglede vrsto in šele ko res ni dela, omogoči zaustavljanje; po vrnitvi iz zaustavljanja pokliče `finish_sleep`. `WakeMatrix<R>` za vsako jedro hrani ločeno, vrstno poravnano vrstico predpomnilnika; izgraditi jo je mogoče neodvisno prek `new` ali deliti `CoreState` izvajalca prek `new_with_state`.
- Oddaljeno izvajanje `!Send` prihodnjega: omejitve `SpawnClient::spawn_on` so `F: AsyncFnOnce() -> T + Send + 'static` in `T: Send + 'static`; okolje zapora in izhod morata prečkati nit, prihodnji, ki ga zapor zgradi v ciljnem jedru, pa lahko ostane `!Send` in lahko nosi `Rc`, `Cell`, `RefCell`. Ciljno jedro zapor izvede po tem, ko nit vstopi v `CoreContext`, in z `try_spawn_local` razporedi prihodnjega; paniko ujamemo in pretvorimo v `MeshError::TaskPanicked`. Rezultat se vrne prek `RemoteJoinHandle<T>`, ta ročaj temelji na `hio_queue::Oneshot` brez-zaklepnem enovrednostnem kanalu; ciljno jedro objavi rezultat brez zaklepavanja, čakanje pa je mogoče na izvirnem jedru, tretjem jedru ali v zunanjem izvajalniku; zavržba ročaja samo prekliče čakanje, ne prekine naloge. Naloga se najprej vnese v vrsto in nato sproži budenje, zato `spawn_on` vrne `(RemoteJoinHandle<T>, Result<()>)`: zunanja vrednost samo kaže, da vnos v vrsto ni uspel, notranja pa poroča o rezultatu budenja že vnese naloge. Ob neuspehu budenja se vrne `MeshError::WakeFailed`, naloga ostane v vhodnem predalu, ročaj še vedno velja, klicatelj pa z `SpawnClient::notify` poskusi ponovno budenje in nato kot navadno čaka na ročaj, da dobi rezultat, brez ponovnega pošiljanja in brez izgube rezultata.
- Simetrično razdeljen posodebnik: `Sharded<T>` za vsako jedro zgradi eno `!Send` instanco storitve na izključni niti, `invoke_on` / `invoke_on_all` / `map_reduce` kličeta med jedri in združita rezultate, `stop` najprej izprazni naloge, nato posamezno prevzame. `invoke_on` pošlje samo en budilni signal: ko naloga zapiše v `SpawnInbox` tega dela, korenni budilec tega dela hkrati označi ciljni prihodnji in zbuditi zanko; zanka dela in signali za ustavitev delita eno interno brez-zaklepnega budilnega mesta `WakeSlot`, pri zamenjavi starega budilca se staro polje samo obesiti na verigo za upokojitev, sproščanje pa čaka na razgradnjo mesta. Vhodne točke za zagon so v treh stopnjah: `start_with` zažene z enotskim parametrom, `start_with_arg` prejme parametre po jedrih, `start_with_enter` po vzpostavitvi gonilnika namesti vstopnega straža, ki živi do izhoda delovne niti in pokriva `init` ter vse klice; `start_with_enter_tick` omogoči izvajalcu dela, da uporabi takt časovnika izvajalca kličalca. `core_cnt`, `stop` in `stop_blocking` se oziroma poizvedeta o številu delov ter asinkrono ali sinhrono zapiranje.
- Razporejanje vtičev: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` pritrdi število jeder, zmogljivost prstana, matriko budenja in strategijo izbire, `split` za vsako jedro vrne en `SockCorePort`, skupno `Arc<CoreLoadTable>` in `Arc<WakeMatrix<R>>`. `CoreLoadTable` za vsako jedro vsebuje eno po vrstici predpomnilnika poravnano `AtomicU32`; `SelectPolicy::PowerOfTwo` izvede samo dve popuščeni branji in v konstantnem času izbere cilj, `RoundRobin` uporabi kursor, privatni za pristanišče, `LeastLoaded` linearno preiskuje; naključni vir je `fastrand::Rng`, seme pa daje kličalec. Vsako razporejanje najprej s `OwnedConnGuard::acquire` zavzame ciljno nalogo mesto, ob polnem prstanu, preklicu ali zapiranju se ob razgradnji ovojnice samodejno razveže. Ciljno jedro s `try_recv_from` ali `drain_inbox` prejme `AdoptedSock<S>`, med življenjskim obdobjem vtiča se število nalog ohrani, ob sprostitvi straža se število tega jedra zmanjša za eno, ob odsotnosti drugih povezav pa pade na nič. `dispatch_to` neposredno dostavi določenemu jedru, `try_recv_envelope_from` vrne `SockEnvelope<S>` s stražem; `new_from_remote_li` z budilnimi ročaji po jedrih neposredno zgradi razporejevalnik, `load_table` / `wake_gate` / `has_pending` pa služijo delovnim niti za poizvedbo.

## Postavitev datotek

- `src/lib.rs`: deklaracije modulov, znova izvozi na korenu cratea, dokumentacija na ravni cratea in omejitve globalnih lintov.
- `src/error.rs`: posamične padeče veje `MeshError` in vzdevek `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` in končni točki `CoreEndpoint` za vsako jedro.
- `src/mpsc.rs`: `MpscInbox` in ročaj proizvajalca `MpscPush`.
- `src/wake.rs`: robo `CoreWakeGate` s štirimi stanji in `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` in `RemoteJoinHandle`, temelječa na `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` simetrično razdeljen posodebnik, vsebuje vhodni predal po delih, budilno mesto, ročno izmenjavo ob zagonu, signale za ustavitev in življenjski ciklus delovnih niti; spodnja meja sklada delovne niti se ujema s časom izvajanja.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` in `SelectPolicy`.
- `examples/spawn_dispatch.rs`: popoln primer oddaljene izvedbe `!Send` future in razporejanja soketov po jedrih.

## Uporaba in vmesnik

Naslednji popoln, zagnljiv primer ustreza `examples/spawn_dispatch.rs`:

```rust
//! Izvajanje `!Send` futures na delavnem jedru in razporejanje soketov med jedri mreže.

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

/// Sprejem delavnega jedra, odloženega na daljavo.
const SPAWN_CORE: usize = 0;

/// Število soketov, predanih razporejevalcu.
const CONN_CNT: usize = 16;

/// Število jedri, ki jih pokriva razporejevalec.
const CORE_CNT: usize = 3;

/// Zmogljivost obroča: vsak razporejen soket se lahko namesti, brez povratka zaradi polne vrste.
const RING_CAP: usize = CONN_CNT;

/// Proračun nalog in opravil, ki jih delavska nit obdeluje na krog.
const BUDGET: usize = 32;

/// Simulirani linearni soket: ni `Copy`, zato se pri razporejanju prenese kot pravi deskriptor.
struct MockUnboundSock {
  /// Edinstven identifikator, ki nadomesti opisnik datoteke.
  fd_id: usize,
}

/// Deterministična naslov partnerja, izpeljan iz identifikatorja soketa.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Vročica za budenje, podprta z neomejenim kanalom.
///
/// Bujenje, izdano med ponovnim pregledom spanja in zaustavljanjem, ostane v vrsti, zato
/// delavska nit se ne bo zataknila na že izdanem obvestilu.
#[derive(Clone)]
struct ParkWake {
  /// Zbudi zaustavljeno delavno nito.
  tx: Sender<()>,
}

impl ParkWake {
  /// Ustvari sprejemni konec, ki ga drži delavska nit, in ustrezojočo vročico.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Ustvari vročico za jedro, ki se nikoli ne zaustavi.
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

/// Lokalni budilec, ki sproži zaustavljanje čakajoče niti.
struct ThreadWake {
  /// Nit, blokirana v `block_on`.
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

/// Na klicoči niti poganja `fut` do zaključka.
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

/// Za eno jedro izprazni odložene naloge in lokalna opravila, dokler se ne nastavi `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` najprej izvede na vrsto postavljene naloge, nato pod celotnim barijem vrat za spanje
    // ponovno preglede nabiralnik in lokalno vrsto, šele nato omogoči zaustavljanje.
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

/// Na `SPAWN_CORE` izvede `!Send` futures in čaka na rezultat.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Notranji rezultat poroča o rezultatu budenja že vnese naloge; tudi če je treba poskusiti budenje znova, ročaj še vedno velja.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dva lokalnata spremenljivka `Rc<Cell>` naredita ta futures `!Send`; oba sta
      // ustvarjena in uporabljena samo na delavnem jedru, nikoli na klicoči niti.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Sprosti zaustavljeno delavno nito, da njena zanka opazi znak zaustavitve.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Z dvojnim naključnim izborom razporedi simulirane sokete in preveri sproščanje obremenitve.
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

  // Jedro 0 deluje kot sprejemnik: vsak soket izbere dvojni
  // naključni izbor, nato se premakne prek usmerjenega obroča ciljnega jedra.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Vsak port izprazni sokete, namenjene svojem jedru.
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

  // Zavrženi sprejeti soket sprostijo vse varovnice in vrnejo tabelo obremenitve na nič.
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

## Ozadje oblikovanja

Medjedrska komunikacija ima dva pogosta pristopa: deljenje ene globalne vrste ali vzpostavitev ločenega kanala za vsak par jedri. Skupna vrsta zahteva globalno sinhronizacijo, kar z večanjem jedri povzroča hujšo konkurenco; ločeni kanali omejijo konkurenco na par jedri, a prostorska zahteva `core_cnt²` obročev lahko presegajo dejansko obseg komunikacije. `hio_mesh` ohrani brez-zaključno lastnost ločenih kanalov, hkrati pa odloži dodelitev prostorov do prvega zapisa: fiksni strošek znaša le `core_cnt²` glave obročev in `core_cnt` vrat za budenje, dejanski strošek pa raste s številom aktivnih usmerjenih parov. Neaktivni pari jedri ne dodelijo prostora in ne povzročijo konkurence vrstic predpomnilnika.

Oblikovanje roba spanja upošteva asimetrijo stroškov na dveh straneh. Proizvajalec za vsako sporočilo izvede le en `light_barrier` in eno branje stanja; cilja `CORE_RUNNING` ali `CORE_NOTIFIED` ne sprožita sistemskega klica. Potrošnik pri vsakem zaustavljanju izvede le en `heavy_barrier` in s ponovnim pregledom vrste po vstopu v spanje prepreči okno izgubljenega budenja. Le proizvajalec, ki preide od `CORE_SLEEPING` v `CORE_PENDING`, pokliče zadnje budenje, šele po odobritvi zadnjega se objavi `CORE_NOTIFIED`; ob neuspehu se vrne v `CORE_SLEEPING`, naslednji proizvajalci s svojim obvestilom znova sprožijo to budenje. Proizvajalec, ki trči na `CORE_PENDING` z že v teku prevzemom, bo čakal, da se zaključi, preden se odloči, zato ne more biti robov, kjer je preverjeno, vendar nikoli dostavljeno, a obravnavano kot obveščeno. Vrata za vsako jedro so ločeno izpolnjena v vrstico predpomnilnika, obvestilo enega proizvajalca ne nevelja spanja sosednjih jedri.

Razporejanje soketov uporablja dvokratno naključno izbiro: vsakič prebere le popuščene števce dveh jedri in izbere lažje obremenjeno, brez globalnega ključa in brez atomskega posnetka vseh jedri. Števci v `CoreLoadTable` so med seboj neodvisni, rezultat izbire je le namig za namestitev, ne sinhronizacijska točka; pravo pravilnost zagotavlja `OwnedConnGuard`, pri polnem obroču, preklicu in zaprtju se ob uničenju ovojke natanko povrne ena zavzetost. Stanje izbiralca ostane s portom na lokalnem jedru, `PowerOfTwo` in `RoundRobin` sta konstantnega časa, `LeastLoaded` pa linearnega.
