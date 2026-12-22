# hio_mesh

Mezijádrová komunikační vrstva runtime hio pro vícejádrová prostředí se sdílenou pamětí a vláknem vázané runtime. Pro každý pár jader udržuje směrovaný kanál s jediným producentem a jediným konzumentem, pro každé jádro drží schránku, do které mohou externí producenti zapisovat konkurentně, a k koordinaci mezijádrového probuzení využívá spací okraje.

Nad kanály a inkousty jsou k dispozici tři subsystémy: `SockDispatcher` rozděluje nespojené sokety přijaté na naslouchací straně podle zatížení mezi jednotlivá jádra; `SpawnHub` vytváří inkousty pro každé jádro a rozděluje je na workera a klienta, přičemž `SpawnClient::spawn_on` předává `!Send` future k provedení na určeném jádře; `Sharded<T>` pro každé jádro drží na věnovaném vlákně instanci služby `!Send` a poskytuje vstupní body pro mezijádrové volání. `Sharded` přímo využívá `SpawnInbox` a probouzecí slot `WakeSlot` uvnitř každé části, aniž by procházel přes `SpawnHub` nebo `WakeMatrix`. Všechny tyto cesty pouze předávají vlastnictví a nesdílejí stav úloh.

## Klíčové vlastnosti

- Líně alokovaný směrový SPSC matic: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje pouze `core_cnt²` hlaviček `CachePad<LazySpscRing<T>>`, pole slotů se alokuje až při prvním zápisu. Nekomunikující směrové páry i nepoužité diagonály nezabírají paměť slotů. `CachePad` je zarovnané na 128 bajtů na x86_64 i aarch64, sousední směrové páry se navzájí nepouštují o cache linie. Matice je `!Sync`, `split` vyčlení unikátní `CoreEndpoint` pro každé jádro; endopoint je `Send` ale `!Sync`, což zajišťuje, že každá kománek má právě jeden producentní a jeden spotřebitelský thread.
- Segmentovaný MPSC inkoust bez krabic: `MpscInbox<T>` přímo ukládá hodnoty pomocí `hio_queue::MpscSeg<T>`, před prvním zařazením nealokuje; stabilní tok znovu využívá bloky o 64 slotech a ponechává dva záložní bloky, takže se již každá zpráva nezabaluje. Při zařazení se nejprve provede `pending_cnt.fetch_add(1, Release)` a teprve pak se zapíše hodnota; opaková kontrola na hranici spánku nevynechá právě publikované prvky. `try_pop` po vyjmutí provede `fetch_sub(1, Release)`; narazí-li na již rezervovaný, ale dosud nepublikovaný prvek, ustoupí místo prázdného čekání. `trim_spare` může záložní bloky vrátit. Rukojeti producenta `MpscPush<'_, T>` a `InboxTx<T>` implementují `Sync` pro podporu sdíleného zápisu více producenty; `InboxRx<T>` a `MpscInbox` prostřednictvím jednobajtového bezzámkového probouzecího slotu `InboxWaker` poskytují `recv_async` a `drain_async` bez pollingu.
- Probuzení spacím okrajem: `CoreWakeGate<R>` koordinuje obě strany čtyřmi stavy `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; stavový automat opotřebovává `hio_queue::SleepGate` a uzavírá jeden Dekkerův okraj společný s executerem a dalšími komponentami hio. Producent nejprve publikuje zprávu, po provedení `light_barrier` přečte stav; pouze úzký okraj `CORE_SLEEPING -> CORE_PENDING` volá `RemoteWake` do jádra systému, `CORE_NOTIFIED` se nastaví až po přijetí backendem. Producent, který narazí na `CORE_PENDING`, čká na dorazení tohoto přebírání, nedoručené přebírání se nepovažuje za oznámené; selže-li probuzení, okraj se vrátí do `CORE_SLEEPING` a další producent (nebo opakování volajícím) obnoví probuzení. Konzument `prepare_sleep` nejprve vstoupí do spánkového stavu (tato operace zahrnuje vyladění zápisových bufferů celého procesu), poté překontroluje frontu, uspání je povoleno pouze tehdy, když opravdu žádná práce není; po návratu z uspání zavolá `finish_sleep`. `WakeMatrix<R>` pro každé jádro drží samostatnou bránu zarovnanou na cache řádku; stav lze vytvořit nezávisle přes `new`, nebo sdílet `CoreState` executersu přes `new_with_state`.
- Vzdálené provedení `!Send` future: Omezení `SpawnClient::spawn_on` jsou `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; prostředí uzavírky i výstup musí být přenositelné mezi vlákny, future sestavené uzavírkou na cílovém jádře může být `!Send` a může držet `Rc`, `Cell`, `RefCell`. Cílové jádro po vstupu vlákna do `CoreContext` provede uzavírku a pomocí `try_spawn_local` naplánuje future; panic je zachycen a převeden na `MeshError::TaskPanicked`. Výsledek se vrací prostřednictvím `RemoteJoinHandle<T>`, který je založen na bezzámkovém jednohodnotovém kanálu `hio_queue::Oneshot`; cílové jádro při publikaci výsledku nezamyká, čekat lze na původním jádře, třetím jádře nebo externím executoru; zaházení rukojeti pouze ukončí čekání, úlohu nezruší. Úloha se nejprve zařadí do fronty a teprve pak se spustí probuzení, `spawn_on` tedy vrací `(RemoteJoinHandle<T>, Result<()>)`: vnější část pouze označuje, zda úloha nebyla zařazena, vnitřní část hlásí výsledek probuzení již zařazené úlohy. Při selhání probuzení se vrátí `MeshError::WakeFailed`; úloha zůstává v inkoustu, rukojeť je stále platná, volající pomocí `SpawnClient::notify` opakuje probuzení a dále běžně `await` rukojeť pro získání výsledku, bez opakového odesílání, výsledek se neztratí.
- Symetrický sharded kontejner: `Sharded<T>` pro každé jádro na vyhrazeném vlákně vytvoří instanci služby `!Send`; `invoke_on` / `invoke_on_all` / `map_reduce` provádějí mezijádrová volání a shromažďují výsledky; `stop` nejprve vyprázdní úlohy a poté je jednotlivě uvolní. `invoke_on` odešle pouze jedno probuzení: po zápisu úlohy do `SpawnInbox` daného fragmentu vlastní kořenový probuzovač fragmentu současně označí cílový Future a probudí smyčku; smyčka fragmentu i signál zastavení sdílejí stejný interní bezzámkový probuzovací slot `WakeSlot`, při výměně starého probuzovače se stará schránka pouze připojí na seznam vyřazených prvků a uvolní se až po zničení slotu. Zahajovací vstupy jsou rozděleny do tří úrovní: `start_with` spouští s jednotkovým parametrem, `start_with_arg` přijímá parametr pro každé jádro, `start_with_enter` po vytvoření spouštěče nainstaluje vstupní stráž, která přežívá do konce života pracovního vlákna a pokrývá `init` i všechna volání; `start_with_enter_tick` umožní fragmentnímu spouštěči pokračovat s časovacím měřítkem běhového prostředí volajícího kódu. `core_cnt`, `stop` a `stop_blocking` slouží k dotazu na počet fragmentů a k asynchronnímu či synchronnímu ukončení.
- Distribuce přes sokety: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixuje počet jader, kapacitu kruhového bufferu, probuzovací matici a volbu strategie; `split` pro každé jádro vrátí `SockCorePort`, sdílený `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` pro každé jádro obsahuje na vyrovnávací řádek zarovnanou hodnotu `AtomicU32`; `SelectPolicy::PowerOfTwo` provede pouze dvě uvolněná čtení a v konstantním čase vybere cíl, `RoundRobin` používá soukromý kurzor portu, `LeastLoaded` provádí lineární prohledání; náhodný zdroj tvoří `fastrand::Rng` a semínko předává volající kód. Při každé distribuci nejprve `OwnedConnGuard::acquire` obsadí cílový slot zatížení; při plném kruhovém bufferu, zrušení nebo uzavření se při zničení obálky automaticky vrátí. Cílové jádro získá `AdoptedSock<S>` prostřednictvím `try_recv_from` nebo `drain_inbox`; po celou dobu existence soketu se počítadlo zatížení udržuje, po uvolnění stráže se počítadlo daného jádra sníží o jedničku a při absenci dalších připojení se vynuluje. `dispatch_to` doručí přímo do určeného jádra, `try_recv_envelope_from` vrátí `SockEnvelope<S>` se stráží; `new_from_remote_li` vytvoří distributor přímo pomocí probuzovacích handleů pro jednotlivá jádra, `load_table` / `wake_gate` / `has_pending` slouží pracovním vláknům k dotazům.

## Dispozice souborů

- `src/lib.rs`: deklarace modulů, reexporty kořene crate, dokumentace na úrovni crate a globální lint omezení.
- `src/error.rs`: jednotlivé chybové větve `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a endopoint každého jádra `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a producentní handle `MpscPush`.
- `src/wake.rs`: čtyřstavový okraj `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` založená na `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` – symetrický sharded kontejner, obsahuje pro každý fragment přijímací schránku, probuzovací slot, zahajovací handshake, signál zastavení a životní cyklus pracovního vlákna; dolní hranice zásobníku pracovního vlákna odpovídá běhovému prostředí.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletní ukázka vzdáleného spuštění `!Send` future a rozpojení socketů podle jader.

## Použití a rozhraní

Níže uvedený kompletní spustitelný příklad odpovídá `examples/spawn_dispatch.rs`:

```rust
//! Provedení `!Send` future na pracovním jádru a rozpočítání soketů mezi jádry mesh.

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

/// Přijetí vzdáleně odvozeného pracovního jádra.
const SPAWN_CORE: usize = 0;

/// Počet soketů předaných distribuérovi.
const CONN_CNT: usize = 16;

/// Počet jader pokrytých distribuérem.
const CORE_CNT: usize = 3;

/// Kapacita prstence: pojme každý rozpočítaný soket, nedojde k odvolání kvůli plné frontě.
const RING_CAP: usize = CONN_CNT;

/// Rozpočet prací a úloh zpracovaných pracovním vláknem v každém kole.
const BUDGET: usize = 32;

/// Simulovaný lineární soket: není `Copy`, při rozpočítání se přemístí jako skutečný deskriptor.
struct MockUnboundSock {
  /// Jediný identifikátor místo popisovače souboru.
  fd_id: usize,
}

/// Deterministická adresa vzdáleného konce odvozená z identifikátoru soketu.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Úchyt probuzení podpořený neomezeným kanálem.
///
/// Probuzení vydané mezi překontrolováním spánku a uspáním zůstane ve frontě, proto
/// pracovní vlákno se nezasekne na již vydaném oznámení.
#[derive(Clone)]
struct ParkWake {
  /// Probuzení uspáného pracovního vlákna.
  tx: Sender<()>,
}

impl ParkWake {
  /// Vytvoření přijímací strany držené pracovním vláknem a odpovídajícího úchytu.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Vytvoření úchytu pro jádro, které se nikdy neuspa.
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

/// Místní buditel úloh pro ukončení uspání čekajícího vlákna.
struct ThreadWake {
  /// Vlákno blokované v `block_on`.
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

/// Na volajícím vlákně rozehnat `fut` do dokončení.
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

/// Pro jediné jádro vyprázdnit odvozené práce a místní úlohy, dokud se nenastaví `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` nejdřív provede čekající práce, poté pod plnou bariérou spací brány
    // překontroluje schránku a místní frontu a teprve pak dovolí uspání.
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

/// Provedení `!Send` future na `SPAWN_CORE` a čekání na výsledek.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Výsledek probuzení pro úlohu, jejíž zpráva o výsledku byla již vložena do fronty; handle zůstává platný i v případě, že bude nutné probuzení opakovat.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Dvě lokální proměnné `Rc<Cell>` dělají z future `!Send`; obě se
      // vytvářejí a používají pouze na pracovním jádru, nikdy na volajícím vlákně.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Uvolnění uspáného pracovního vlákna, ať jeho smyčka zahlédne zastavovací příznak.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Rozpočítání simulovaných soketů dvojím náhodným výběrem a kontrola uvolnění zátěže.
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

  // Jádro 0 hraje roli přijímajícího: každý soket vybere
  // dvojí náhodná strategie a přesměruje přes směrovaný prstenec cílového jádra.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Každý port vyprázdní sokety určené svému jádru.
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

  // Zahození přijatých soketů uvolní všechny strážce a tabulku zátěže svede na nulu.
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

## Zázemí návrhu

Mezijádrová komunikace má dvě běžné cesty: sdílená globální fronta, nebo samostatný kanál pro každý pár jader. Sdílená fronta vyžaduje globální synchronizaci – čím víc jader, tím větší konkurence; samostatné kanály omezí konkurenci na jeden pár jader, ale paměť slotů pro `core_cnt²` prstenců může daleko přesahovat skutečný objem komunikace. `hio_mesh` si zachovává bezuzavírací povahu samostatných kanálů a zároveň odkládá alokaci slotů až na první zápis: pevná cena je jen `core_cnt²` hlaviček prstenců a `core_cnt` buditelů, skutečná cena roste s počtem aktivních směrových párů. Neaktivní páry jader nealokuje žádné sloty ani nezpůsobují konflikt cache řádků.

Design spacího okraje odpovídá asymetrickým nákladům obou stran. Producent pro každou zprávu provede jen jedno `light_barrier` a jedno čtení stavu; cíl `CORE_RUNNING` nebo `CORE_NOTIFIED` nevyžaduje systémové volání. Konzument při každém uspání provede jen jedno `heavy_barrier` a překontrolováním fronty po vstupu do spánkového stavu uzavře okno ztraceného probuzení. Volat backend probuzení je povinen jen producent, který přebírá z `CORE_SLEEPING` do `CORE_PENDING`; `CORE_NOTIFIED` se publikuje až po přijetí backendem. Selže-li, okraj se vrátí do `CORE_SLEEPING` a oznámení dalšího producenta obnoví probuzení. Producent, který narazí na `CORE_PENDING` s právě proběhujícím přebíráním, počká, než se rozhodne, a tím se zabrání okraji, kdy by se „přebíráno, ale nikdy nedoručeno“ považovalo za oznámeno. Brány pro každé jádro samostatně vyplňují cache řádky, oznámení jednoho producenta nezneplatní spací stav sousedního jádra.

Umisťování socketů používá dvouvolbovou náhodnou volbu: při každém kroku se čtou pouze relaxované hodnoty počítadel dvou jader a vybere se méně zatížené, není potřeba globální zámek ani atomární snapshot všech jader. Počítadla v `CoreLoadTable` jsou na sebe nezávislá, výsledek volby je pouze hint k umístění, nikoli synchronizační bod; skutečnou správnost zajišťuje `OwnedConnGuard`, při plné komouze, zrušení i uzavření se obsazení přesně jednou odvolá při destrukci obálky. Stav voliče zůstává na daném portu a jádře, `PowerOfTwo` i `RoundRobin` běží v konstantním čase, `LeastLoaded` provádí lineární sken.
