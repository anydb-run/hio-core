# hio_mesh

A hio futtatókörnyezet magok közti kommunikációs rétege, megosztott memóriás többmagos és szálhoz rögzített futtatókörnyezetekhez. Minden magpárra fenntart egy irányított, egytermelő-egyesfogyasztó csatornát, minden maghoz egy bejövő dobozt, amelybe külső termelők párhuzamosan írhatnak, és alvásél-koordinálással szabályozza a magok közti ébresztést.

A csatornák és beérkező tárolók fölött három alrendszert biztosít: a `SockDispatcher` a figyelő oldalon fogadott, még nem kötött socketeket terhelés szerint osztja szét a magok között; a `SpawnHub` magonként hozza létre a beérkező tárolókat, és workerre, illetve clientre bontja azokat; a `SpawnClient::spawn_on` pedig a `!Send` future-öket a megadott magra küldi végrehajtásra. A `Sharded<T>` minden mag számára egy-egy, saját szálon tartott `!Send` szolgáltatáspéldányt tart fenn, és belépési pontot kínál a magok közötti hívásokhoz. A `Sharded` közvetlenül az egyes szeletek belső `SpawnInbox`-át és `WakeSlot` ébresztőhelyét használja, nem halad át a `SpawnHub`-on vagy a `WakeMatrix`-en. Ezek az utak kizárólag tulajdonjogot adnak át, a feladat állapotát nem osztják meg.

## Főbb jellemzők

- Lazy-allokációs irányított SPSC mátrix: a `MeshSpscMatrix::new(core_cnt, ring_cap)` csak `core_cnt²` db `CachePad<LazySpscRing<T>>` fejből áll, a slot-array-ek csak az első írásnál kerülnek allokációra. A nem kommunikáló irányított párok és a nem használt átlók nem foglalnak slotot. A `CachePad` x86_64-en és aarch64-en 128 bájtra igazodik, így a szomszédos irányított párok nem versengenek cache-sorért. A mátrix `!Sync`, a `split` magonként egyetlen `CoreEndpoint`-et válogat ki; az endpoint `Send`, de `!Sync`, így minden gyűrűhöz pontosan egy producer- és egy consumer-szál tartozik.
- Szegmentált, doboz nélküli MPSC-beérkező tároló: az `MpscInbox<T>` közvetlenül `hio_queue::MpscSeg<T>` formában tárolja az értékeket, az első behelyezés előtt nem foglal memóriát, stabil forgalom mellett 64 helyes blokkokat használ újra, és két tartalékblokkot tart fenn, így minden üzenethez már nem kell dobozt létrehozni. Behelyezéskor először `pending_cnt.fetch_add(1, Release)`, majd az érték írása történik, így az alvás peremén végzett újraellenőrzés nem hagyja ki az éppen közzétett elemeket; a `try_pop` kivétel után `fetch_sub(1, Release)`-et hajt végre, és ha már helyet foglaló, de még nem közzétett elembe ütközik, visszalép a pörgés helyett; a `trim_spare` visszaadhatja a tartalékblokkokat. A `MpscPush<'_, T>` és az `InboxTx<T>` termelőkezelők `Sync`-et valósítanak meg a többtermelős közös írás támogatására, az `InboxRx<T>` és az `MpscInbox` pedig az egysoros, zárolásmentes `InboxWaker` ébresztőhelyen keresztül nullapollingeres `recv_async` és `drain_async` műveletet biztosít.
- Alvásél-ébresztés: a `CoreWakeGate<R>` négy állapottal koordinál mindkét oldalt: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; az állapotgép az `hio_queue::SleepGate`-t használja fel, és ugyanazt a Dekker-élvot zárja le a futtatóval és az egyéb hio komponensekkel. A termelő először publikálja az üzenetet, majd `light_barrier`-t futtatva olvas el állapotot; csak a `CORE_SLEEPING -> CORE_PENDING` szűk él hívja meg a `RemoteWake`-et a magba belépéshez, a háttér fogadása után áll `CORE_NOTIFIED`-ra. A `CORE_PENDING`-re futó termelő megvárja az átvétel véglegesítését, nem tekinti be nem juttatott átvételt bejelentettnek; ébresztési hiba esetén az él visszalép `CORE_SLEEPING`-re, és a következő termelő (vagy a hívó újrapróbálkozása) ismét indítja az ébresztést. A fogyasztó `prepare_sleep`-je először alvási állapotba lép (a művelet önmagában futtat teljes folyamatú írópuffer-üresítést), majd újból ellenőrzi a sort, és csak ha ténylegesen nincs munka, hagy parkolni; a parkolás visszatérése után `finish_sleep`-t hív. A `WakeMatrix<R>` minden maghoz egy gyorsítótároló-sorba igazított, önálló ajtót tárol; a `new`-val függetlenül építhető, a `new_with_state`-tel pedig a futtató `CoreState`-jét megoszthatja.
- `!Send` future-ök távoli végrehajtása: a `SpawnClient::spawn_on` megkötései `F: AsyncFnOnce() -> T + Send + 'static` és `T: Send + 'static`; a zárlat környezetének és kimenetének szálak között kell átadódnia, a zárlat által a célmagon létrehozott future viszont lehet `!Send`, és tarthat `Rc`-t, `Cell`-t, `RefCell`-t. A célmag a szál `CoreContext`-be lépése után hajtja végre a zárlatot, és a `try_spawn_local` segítségével ütemezi a future-t; a panic elkapásra kerül, és `MeshError::TaskPanicked`-dé alakul. Az eredményt a `RemoteJoinHandle<T>` adja vissza; ez a kezelő a `hio_queue::Oneshot` zárolásmentes, egyértékű csatornájára épül, a célmag az eredmény közzétételekor nem használ zárolást, és az eredeti magon, egy harmadik magon vagy külső végrehajtóban is várható rá; a kezelő eldobása csak megszünteti a várakozást, a feladatot nem szakítja meg. A feladat először sorba kerül, majd ébresztés történik, ezért a `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` értéket ad vissza: a külső rész csak azt jelzi, hogy a feladat nem került sorba, a belső rész a már sorba helyezett feladat ébresztésének eredményét jelenti. Ébresztési hiba esetén `MeshError::WakeFailed` tér vissza, a feladat továbbra is a beérkező tárolóban van, a kezelő érvényes marad, a hívó fél a `SpawnClient::notify` segítségével újrapróbálhatja az ébresztést, majd a szokásos módon await-elve a kezelőt megkapja az eredményt; nincs szükség ismételt beküldésre, és az eredmény sem vész el.
- Szimmetrikus szegmentált konténer: a `Sharded<T>` minden mag számára egy-egy, saját szálon létrehozott `!Send` szolgáltatáspéldányt állít elő; az `invoke_on` / `invoke_on_all` / `map_reduce` magok közötti hívásokat végez, és összesíti az eredményeket; a `stop` először kiüríti a feladatokat, majd egyenként felszabadítja őket. Az `invoke_on` csak egyetlen ébresztést küld: miután a feladat beíródott az adott szelet `SpawnInbox`-ába, a szelet saját gyökér-ébresztője egyszerre jelöli meg a cél Future-t, és ébreszti fel a ciklust; a szeletciklus és a leállítási jelzés ugyanazt a belső, zárolásmentes `WakeSlot` ébresztőhelyet használja, a régi ébresztő lecserélésekor csak a régi dobozt akasztja a nyugdíjas láncra, és felszabadítása csak az ébresztőhely destruktora után történik. A indítási belépés három szintű: a `start_with` egységparaméterrel indít, a `start_with_arg` magonkénti paramétert fogad, a `start_with_enter` pedig a meghajtó létrehozása után telepít egy olyan belépővédőt, amely a munkaszállal együtt él a kilépésig, és lefedi az `init`-et és az összes hívást; a `start_with_enter_tick` lehetővé teszi, hogy a szeletvégrehajtó a hívó fél futásidejének időmérő skáláját használja. A `core_cnt`, a `stop` és a `stop_blocking` rendre a szeletek számát, illetve az aszinkron vagy szinkron leállítást kérdezi le.
- Socketek szétosztása: a `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` rögzíti a magok számát, a gyűrű kapacitását, az ébresztőmátrixot és a kiválasztási stratégiát; a `split` magonként egy `SockCorePort`-ot, valamint közös `Arc<CoreLoadTable>`-et és `Arc<WakeMatrix<R>>`-t ad. A `CoreLoadTable` magonként egy gyorsítótár-sorhoz igazított `AtomicU32`-ből áll; a `SelectPolicy::PowerOfTwo` csak két lazított olvasást végez, és konstans idő alatt választja ki a célt, a `RoundRobin` portonkénti privát kurzort használ, a `LeastLoaded` lineárisan vizsgál végig; a véletlenszerű forrás a `fastrand::Rng`, magját a hívó fél adja meg. Minden szétosztás először az `OwnedConnGuard::acquire` segítségével foglalja le a cél terhelési helyét; a gyűrű megtelésekor, megszakításkor vagy lezáráskor a boríték destruktora során automatikusan visszavonódik. A célmag a `try_recv_from` vagy a `drain_inbox` segítségével szerzi meg az `AdoptedSock<S>`-t; a socket élettartama alatt a terhelésszámláló fennmarad, a védő felszabadítása után az adott mag számlálója eggyel csökken, és ha nincs más kapcsolat, nullára áll. A `dispatch_to` közvetlenül a megadott magra küldi az adatot, a `try_recv_envelope_from` a védővel együtt a `SockEnvelope<S>`-t hozza vissza; a `new_from_remote_li` magonkénti ébresztőkezelőkkel közvetlenül hoz létre szétosztót, a `load_table` / `wake_gate` / `has_pending` pedig a munkaszálak számára biztosít lekérdezhető információt.

## Fájl-elrendezés

- `src/lib.rs`: moduldeklarációk, crate-gyökre való újrakötési exportok, crate-szintű dokumentáció és globális lint-korlátok.
- `src/error.rs`: a `MeshError` egyes hibaágai és a `Result<T>` alias.
- `src/spsc.rs`: a `MeshSpscMatrix` és a magonkénti endpoint `CoreEndpoint`.
- `src/mpsc.rs`: az `MpscInbox` és a producer-handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` négyállapotú él és `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` és a `hio_queue::Oneshot`-on alapuló `RemoteJoinHandle`.
- `src/sharded/`: a `Sharded<T>` szimmetrikus szegmentált konténer, amely tartalmazza az egyes szeletek beérkező tárolóit, ébresztőhelyeit, indítási kézfogását, leállítási jelzéseit és a munkaszálak élettartamát; a munkaszálak veremének alsó korlátja megegyezik a futtatókörnyezetével.
- `src/dispatch.rs`: a `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` és a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: teljes demó a távolsági `!Send` future futtatásról és a magonkénti socket-dispatchről.

## Használat és interfész

A következő teljes, futtatható példa az `examples/spawn_dispatch.rs`-t mutatja:

```rust
//! Egy `!Send` future futtatása egy munkamagon, és a szoketek elosztása a hálózat magjai között.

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

/// Távoll generálású munkamag befogadása.
const SPAWN_CORE: usize = 0;

/// A diszpécsernek átadott szoketek száma.
const CONN_CNT: usize = 16;

/// A diszpécser által lefedett magok száma.
const CORE_CNT: usize = 3;

/// Gyűrűkapacitás: minden elosztott szoket befér, a sor megtelése nem okoz visszavonást.
const RING_CAP: usize = CONN_CNT;

/// Munkamenetenkénti művelet- és feladatköltség keret.
const BUDGET: usize = 32;

/// Lineáris szoket szimulálása: nem `Copy`, ezért diszpécselésnél valós leíróként mozog.
struct MockUnboundSock {
  /// Fájllíró helyett egyedi azonosító.
  fd_id: usize,
}

/// A szoket-azonosítóból levezetett determinisztikus társoldali cím.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Korlátlan csatornán alapuló ébresztési kezelő.
///
/// Az alvás újbóli ellenőrzése és a parkolás közötti ébresztések a sorban maradnak, így
/// a munkaszál nem blokkol már leadott értesítésen.
#[derive(Clone)]
struct ParkWake {
  /// Egy parkolt munkaszál ébresztése.
  tx: Sender<()>,
}

impl ParkWake {
  /// A munkaszál által tartott fogadó vég és a kezelő létrehozása.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Kezelő létrehozása egy soha nem parkoló maghoz.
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

/// Várakozó szálak parkolásából felszabadító lokális feladat-ébresztő.
struct ThreadWake {
  /// A `block_on`-ban blokkolt szál.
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

/// A `fut` hajtatása befejezésig a hívó szalon.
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

/// Egy magon generált műveletek és lokális feladatok üresítése, amíg be nem áll a `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // A `run_step` először a sorban álló műveleteket futtatja, majd az alvásajtó teljes barrier-e alatt
    // újból ellenőrzi a bejövő dobozt és a lokális sorokat, csak utána hagy parkolni.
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

/// Egy `!Send` future futtatása a `SPAWN_CORE`-n és az eredményre várakozás.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // A belső eredmény a már sorba helyezett feladat ébresztésének eredményét jelenti; még ha újra kell is próbálni az ébresztést, a kezelő érvényes marad.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Két `Rc<Cell>` lokális változó teszi `!Send`-dé a future-t; mindkettőt csak
      // a munkamagon hozzák létre és használják, soha a hívó szalon.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // A parkolt munkaszál felszabadítása, hogy a ciklusa észrevegye a leállási jelet.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Szimulált szoketek elosztása két véletlen kiválasztással, terhelésszabadítás ellenőrzésével.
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

  // A 0. mag fogadó: minden szoketet a hatvány-két véletlen
  // stratégia választ, és a célmag irányított gyűrűjén keresztül mozog.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Minden port a saját magjára küldött szoketeket üresíti ki.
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

  // A fogadott szoketek eldobása minden őrt felszabadít, és a terheléstáblát nulláz.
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

## Tervezési háttér

A magok közti kommunikációnak két gyakoribb megközelítése van: közös globális sor, vagy minden magpárra külön csatorna. A közös sor globális szinkronizációt igényel, és minél több mag, annál hevesebb a vitatás; a külön csatornák a vitatást egyetlen magpárra korlátozzák, de a `core_cnt²` gyűrű idom-memóriája jóval meghaladhatja a tényleges kommunikációs forgalmat. A `hio_mesh` megőrzi a külön csatornák zár nélküli természetét, miközben az idom-kihasználást az első írásig halasztja: a fix költség mindössze `core_cnt²` gyűrűfej és `core_cnt` ébresztési ajtó, a tényleges költség pedig az aktív irányított párok növekedésével nő. Inaktív magpárok nem használnak idomot, és gyorsítótároló-sor-vitatást sem okoznak.

Az alvásél kialakítása mindkét oldal költségeinek aszimmetriáját célozza meg. A termelő minden üzeneten csak egyetlen `light_barrier`-t és egyetlen állapotolvasást fut le; `CORE_RUNNING` vagy `CORE_NOTIFIED` cél esetén nem indul rendszerhívás. A fogyasztó minden parkolásnál egyetlen `heavy_barrier`-t fut, és az alvási állapotba lépés utáni sorújbé ellenőrzéssel lezárja az elveszett ébresztés ablakát. Csak a `CORE_SLEEPING`-ről `CORE_PENDING`-re történő átállást végző termelő hívja meg a háttér ébresztését, a háttér fogadása után publikálja a `CORE_NOTIFIED`-et; sikertelenségnél visszalép `CORE_SLEEPING`-re, és a későbbi termelők értesítései újból indítják az ébresztést. A `CORE_PENDING`-re futó, úton lévő átvételt megérintő termelő megvárja a véglegesítést, így nem léphet fel olyan él, ahol az átvehette de soha nem juttatott üzenetet bejelentettnek tekintik. Az ajtók magonként függetlenül töltik a gyorsítótároló-sorokat; egy termelő értesítése nem érvényteleníti a szomszédos mag alvási állapotát.

A socket-elhelyezés másodlagos véletlenszerű választást alkalmaz: minden alkalommal két mag laza számlálóját olvassa és a könnyebbet választja; globális lockra nincs szükség, sem egy minden magra kiterjedő atomi pillanatképére. A `CoreLoadTable` számlálói egymástól függetlenek; a választás eredménye csupán elhelyezési utalás, nem szinkronizációs pont. A valódi helyességet az `OwnedConnGuard` garantálja: a gyűrű telítettsége, az elvetés és a bezárás a borító destruktusával pontosan egyszer visszavonja a foglalást. A választó állapot a porttal együtt a helyi magon marad; a `PowerOfTwo` és a `RoundRobin` konstans idejű, a `LeastLoaded` lineáris pásztázás.
