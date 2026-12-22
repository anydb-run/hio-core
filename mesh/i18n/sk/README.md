# hio_mesh

Vrstva medzijadrovej komunikácie pre runtime hio, určená pre viacjadré systémy s súdelanou pamäťou a runtime viazané na vlákno. Pre každý pár jadier udržiava jeden smerovaný kanál s jediným producentom a jediným spotrebiteľom, pre každé jadro udržiava poštovú schránku, do ktorej môžu externí producenti zapisovať súbežne, a pomocou spacieho okraja koordinuje prebúdanie medzi jadzormi.

Nad kanálmi a doručovacími schránkami sú k dispozícii tri subsystémy: `SockDispatcher` rozdeľuje neviazané sokety prijaté na strane počúvania podľa zaťaženia medzi jednotlivé jadrá; `SpawnHub` vytvára pre každé jadro doručovaciu schránku a rozdeľuje ju na workerov a klienta, pričom `SpawnClient::spawn_on` odovzdáva future `!Send` na vykonanie určenému jadru; `Sharded<T>` udržiava pre každé jadro na samostatnom vlákne inštanciu služby `!Send` a poskytuje vstupný bod pre medzijadrové volania. `Sharded` priamo využíva vnútorné `SpawnInbox` a budiacu štruktúru `WakeSlot` každého segmentu, pričom neprechádza cez `SpawnHub` ani `WakeMatrix`. Všetky tieto cesty prenášajú iba vlastníctvo a nezdieľajú stav úloh.

## Hlavné vlastnosti

- Lenivo alokovaná orientovaná SPSC matica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje len `core_cnt²` hlavičiek `CachePad<LazySpscRing<T>>`, pole slotov sa alokuje až pri prvom zapise. Nekomunikujúce orientované dvojice a nepoužívané diagonály nezaberajú pamäť pre sloty. `CachePad` je zarovnaný na 128 bajtov na x86_64 aj aarch64, susedné orientované dvojice sa navzájom nesúťažia o cache riadky. Matica je `!Sync`, `split` vykrájavia pre každé jadro jedinečný `CoreEndpoint`; konečný bod je `Send` ale `!Sync`, čo zaisťuje, že každý prsteň má práve jedno producentské a jedno spotrebiteľské vlákno.
- Segmentovaná MPSC doručovacia schránka bez obálok: `MpscInbox<T>` ukladá hodnoty priamo pomocou `hio_queue::MpscSeg<T>`, pričom pred prvým zaradením nealokuje žiadnu pamäť; pri stabilnom toku opakovane využíva bloky so 64 slotmi a ponecháva dva záložné bloky, takže sa už jednotlivé správy nezabalujú do obálok. Pri zaradení sa najprv vykoná `pending_cnt.fetch_add(1, Release)` a potom sa zapíše hodnota; opätovná kontrola na hranici spánku tak nevynechá práve odosielaný prvok. `try_pop` po vybratí vykoná `fetch_sub(1, Release)` a pri nájdení prvku, ktorý je rezervovaný, ale ešte nebol odoslaný, ustúpi namiesto prázdneho čakania; `trim_spare` môže záložné bloky vrátiť. Rukoväti producenta `MpscPush<'_, T>` a `InboxTx<T>` implementujú `Sync`, aby umožňovali zdieľané zapisovanie viacerým producentom; `InboxRx<T>` a `MpscInbox` poskytujú prostredníctvom jednobajtovej bezlockovej budiacej štruktúry `InboxWaker` funkcie `recv_async` a `drain_async` bez pollingu.
- Prebúdzanie spaciím okrajom: `CoreWakeGate<R>` koordinoval obidve strany pomocou štyroch stavov `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stavový automat rezuje `hio_queue::SleepGate` a uzatvára ten istý Dekkerov okraj s executorom a ostatnými hio komponentmi. Producent najprv publikuje správu, po vykonaní `light_barrier` prečíta stav; až tento úzky okraj `CORE_SLEEPING -> CORE_PENDING` vyvolá `RemoteWake` do jadra, nastavenie `CORE_NOTIFIED` sa stane až po prijatí od backendu. Producent, ktorý narazí na `CORE_PENDING`, čaká, kým toto uznanie nedojde do konca, nerezeguje na nedoručené uznanie ako na oznámené; pri zlyhaní prebúdzania sa okraj vráti do `CORE_SLEEPING`, ďalší producent (alebo opakované volanie) spustí prebudenie znova. Spotrebiteľ `prepare_sleep` najprv prejde do spacieho stavu (táto operácia zahŕňa odplach zapisovačského buffera celého procesu), potom opäť skontroluje radu, zavesenie je povolené len ak naozaj nie je práca; po návrate zo zavesenia sa volá `finish_sleep`. `WakeMatrix<R>` pre každé jadro udržiava nezávislú bránu zarovnanú na cache líniu, možno ju vytvoriť nezávisle cez `new`, alebo zdieľať `CoreState` executora cez `new_with_state`.
- Vzdialené vykonávanie future `!Send`: podmienkami pre `SpawnClient::spawn_on` sú `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`, pričom prostredie uzávery aj výstup musia byť prenosné medzi vláknami. Future vytvorené uzáverou v cieľovom jadre však môže byť `!Send` a môže držať `Rc`, `Cell` či `RefCell`. Cieľové jadro po vstupe vlákna do `CoreContext` vykoná uzáver a pomocou `try_spawn_local` naplánuje future; panic sa zachytí a premení na `MeshError::TaskPanicked`. Výsledok sa vráti prostredníctvom `RemoteJoinHandle<T>`, ktorý je založený na bezlockovom jednosmernom kanáli s jednou hodnotou `hio_queue::Oneshot`. Cieľové jadro pri odosielaní výsledku neuzamyká žiadne zdroje, takže čakať možno v pôvodnom jadre, treťom jadre alebo na externom exekútori; zahodenie rukoväte iba ukončí čakanie, nie úlohu. Úloha sa najprv zaradí do frontu a až potom sa zobudí, preto `spawn_on` vracia `(RemoteJoinHandle<T>, Result<()>)`: vonkajšia časť označuje iba stav „nezaradené“, zatiaľ čo vnútorná hlási výsledok budenia úlohy, ktorá už bola zaradená. Ak budenie zlyhá, vráti sa `MeshError::WakeFailed`; úloha zostáva v doručovacej schránke a rukoväť je naďalej platná. Volajúci môže pomocou `SpawnClient::notify` budenie skúsiť znova a potom na rukoväti pokračovať s `await`, pričom nie je potrebné úlohu odosielať opätovne a výsledok sa nestratí.
- Symetrický segmentovaný kontajner: `Sharded<T>` vytvára pre každé jadro na samostatnom vlákne inštanciu služby `!Send`. `invoke_on` / `invoke_on_all` / `map_reduce` realizujú medzijadrové volania a zhromažďujú výsledky, zatiaľ čo `stop` najprv vyprázdni úlohy a potom ich postupne uvoľní. `invoke_on` odosiela budenie iba raz: po zapísaní úlohy do `SpawnInbox` príslušného segmentu označí koreňový budič segmentu súčasne cieľové Future a zobudí cyklus. Cyklus segmentu a signál zastavenia zdieľajú rovnakú vnútornú bezlockovú budiacu štruktúru `WakeSlot`; pri nahradení starého budiča sa stará schránka iba pripojí k zoznamu vyradených a uvoľní sa až pri jej deštrukcii. Spúšťanie prebieha v troch úrovniach: `start_with` spustí kontajner s jednotkovým parametrom, `start_with_arg` prijíma parameter pre každé jadro a `start_with_enter` po vytvorení ovládača nainštaluje strážcu vstupu, ktorý pretrváva spolu s pracovným vláknom až do ukončenia a prepíše `init` aj všetky volania; `start_with_enter_tick` umožní exekútoru segmentu používať časovacie jednotky bežného prostredia volajúceho. `core_cnt`, `stop` a `stop_blocking` slúžia na zistenie počtu segmentov a na asynchrónne alebo synchrónne vypnutie.
- Distribúcia soketov: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixuje počet jadier, kapacitu prstenca, budiacu maticu a stratégiu výberu; `split` pridelí každému jadru `SockCorePort`, zdieľaný `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` obsahuje pre každé jadro na cache line zarovnanú hodnotu `AtomicU32`; `SelectPolicy::PowerOfTwo` vykoná iba dve uvoľnené čítania a v konštantnom čase vyberie cieľ, `RoundRobin` používa súkromný posuvník pre každý port a `LeastLoaded` vykoná lineárne prechádzanie; náhodným zdrojom je `fastrand::Rng` so seedom určeným volajúcim. Pri každej distribúcii najprv `OwnedConnGuard::acquire` rezervuje cieľový slot zaťaženia; ak je prstenec plný, operácia bola zrušená alebo sa distribútor zavrel, rezervácia sa automaticky zruší pri deštrukcii obálky. Cieľové jadro získa `AdoptedSock<S>` pomocou `try_recv_from` alebo `drain_inbox`; kým soket existuje, počet zaťaženia sa udržiava, pričom po uvoľnení strážcu sa hodnota pre dané jadro zníži o jeden a pri absencii ďalších pripojení sa vynuluje. `dispatch_to` doručí správu priamo určenému jadru a `try_recv_envelope_from` ju vezme späť spolu so strážcom v podobe `SockEnvelope<S>`; `new_from_remote_li` vytvorí distribútor priamo pomocou budiacich rukovätí jednotlivých jadier, pričom `load_table` / `wake_gate` / `has_pending` umožňujú pracovným vláknam zisťovať príslušné informácie.

## Rozmiestnenie súborov

- `src/lib.rs`: deklarácie modulov, re-exports na koreni crate, dokumentácia na úrovni crate a globálne obmedzenia lint.
- `src/error.rs`: jednotlivé chybové vetvy `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a konečný bod pre každé jadro `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a produktorský handle `MpscPush`.
- `src/wake.rs`: štvorstavový okraj `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` založený na `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>`, symetrický segmentovaný kontajner obsahujúci doručovacie schránky a budiace štruktúry pre každý segment, spúšťací protokol, signály zastavenia a životný cyklus pracovných vlákien; dolná hranica zásobníka pracovného vlákna je rovnaká ako počas bežného chodu.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletná ukázka vzdialeného vykonania `!Send` futures a distribúcie soketov podľa jadier.

## Použitie a rozhranie

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/spawn_dispatch.rs`:

```rust
//! Vykonanie `!Send` future na pracovnom jadre a distribúcia soketov medzi jadzormi meshu.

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

/// Prijíma vzdialeno spustené pracovné jadro.
const SPAWN_CORE: usize = 0;

/// Počet soketov odovzdaných distribuérovi.
const CONN_CNT: usize = 16;

/// Počet jadier pokrytých distribuérom.
const CORE_CNT: usize = 3;

/// Kapacita kruhu: zahŕňa každý distribuovaný soket, žiadne odvolanie kvôli plnej radu.
const RING_CAP: usize = CONN_CNT;

/// Rozpočet prác a úloh, ktoré pracovné vlákno spracuje v každom kole.
const BUDGET: usize = 32;

/// Simulovaný lineárny soket: nie je `Copy`, preto sa pri distribúcii presúva ako skutočný deskriptor.
struct MockUnboundSock {
  /// Unikátne označenie nahradzujúce deskriptor súboru.
  fd_id: usize,
}

/// Deterministická adresa protistrany odvodená od identifikátora soketu.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Úchyt prebudenia podporovaný neobmedzeným kanálom.
///
/// Prebudenie vyslané medzi opätovnou kontrolou spánku a zavesením zostane v radu, preto
/// pracovné vlákno sa nezasekne na už vyslanom oznámení.
#[derive(Clone)]
struct ParkWake {
  /// Prebudenie zaveseného pracovného vlákna.
  tx: Sender<()>,
}

impl ParkWake {
  /// Vytvorenie prijímača držaného pracovným vlakom a príslušného úchytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Vytvorenie úchytu pre jadro, ktoré sa nikdy nezavísa.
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

/// Lokálny prebudzovač úlohy, ktorý ukončí zavesenie čakajúceho vlákna.
struct ThreadWake {
  /// Vlákno zablokované v `block_on`.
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

/// Na volajúcom vlákne poháňa `fut` až do dokončenia.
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

/// Pre jedno jadro vyprázdni odvodené práce a lokálne úlohy, kým sa nenastaví `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` najprv vykoná zaradené práce, potom pod plnou bariérou spacej brány
    // opäť skontroluje poštovú schránku a lokálny rad, a až potom povoľí zavesenie.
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

/// Vykonanie `!Send` future na `SPAWN_CORE` a čakanie na výsledok.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Vnútorná časť hlási výsledok budenia úlohy, ktorá už bola zaradená; aj keby bolo nutné budenie skúsiť znova, rukoväť zostáva platná.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dve lokálne premenné `Rc<Cell>` robia tento future `!Send`; obe sa
      // vytvárajú a používajú len na pracovnom jadre, nikdy nie na volajúcom vlákne.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Uvoľnenie zaveseného pracovného vlákna, aby jeho slučka zistila príznak zastavenia.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Distribúcia simulovaných soketov kvadratickou náhodnou voľbou a kontrola uvoľnenia záťaže.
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

  // Jadro 0 slúži ako prijímač: každý soket sa vyberá kvadratickou
  // stratégiou a presúva sa cez smerovaný kruh cieľového jadra.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Každý port vyprázdni sokety určené pre jeho jadro.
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

  // Znehodnotenie prijatých soketov uvoľní všetky stráže a resetuje tabuľku záťaže na nulu.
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

## Dôvody dizajnu

Medzijadrová komunikácia má dva bežné prístupy: zdieľaný globálny rad alebo nezávislé kanály pre každý pár jadier. Zdieľaný rad vyžaduje globálnu synchronizáciu, čím viac jadier, tým väčšia konkurencia; nezávislé kanály obmedzia konkurenciu na jeden pár jadier, ale pamäť slotov pre `core_cnt²` kruhov môže výrazne presahovať skutočný objem komunikácie. `hio_mesh` zachováva bezzámkovú vlastnosť nezávislých kanálov a zároveň odkladá alokáciu slotov až na prvý zápis: fixný náklad je len `core_cnt²` hláv kruhov a `core_cnt` prebudzovacích brán, skutočný náklad rastie s počtom aktívnych smerovaných párov. Neaktívne páry jadier nepriradzujú sloty ani nevyvolávajú konkurenciu na cache líniách.

Dizajn spacieho okraja smeruje na asymetrické náklady oboch strán. Producent pri každej správe vykoná len jedno `light_barrier` a jedno čítanie stavu; cieľ v stave `CORE_RUNNING` alebo `CORE_NOTIFIED` nevyvolá systémové volanie; spotrebiteľ pri každom zavesení vykoná len jedno `heavy_barrier` a opakovaná kontrola radu po vstupe do spacieho stavu uzavrie okno strateného prebudenia. Až producent, ktorý prevzme `CORE_SLEEPING` do `CORE_PENDING`, vyvolá backendové prebudenie; backend publikuje `CORE_NOTIFIED` až po prijatí; pri zlyhaní sa okraj vráti do `CORE_SLEEPING`, nasledujúce oznámenia od ďalších producentov znovu spustia toto prebudenie. Producent, ktorý narazí na bežiaci claim `CORE_PENDING`, počká, kým sa nepotvrdí, a až potom sa rozhodne, takže neexistuje okraj, kde „už prijaté, ale nikdy nedoručené" by sa považovalo za oznámené. Brány sa pre každé jadro nezávisle plnia cache línie, oznámenie od jedného producenta nespôsobí zneplatnenie spacieho stavu susedného jadra.

Umiestnenie soketov používa kvadratický náhodný výber: pri každom kroku sa prečítajú len uvoľnené počítadlá dvoch jadier a vyberie sa ľahší, bez globálnej zámky aj bez atómovej snímky všetkých jadier. Počítadlá `CoreLoadTable` sú navzájom nezávislé, výsledok výberu je len usmernenie na umiestnenie, nie synchronizačný bod; skutočnú správnosť zaisťuje `OwnedConnGuard`, plný prsteň, zrušenie aj zavretie sa presne odvážia jednou obsadením pri deštrukcii obalu. Stav selektora zostáva s portom v danom jadre, `PowerOfTwo` a `RoundRobin` sú konštantného času, `LeastLoaded` robí lineárne skenovanie.
