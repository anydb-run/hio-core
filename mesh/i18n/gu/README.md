# hio_mesh

hio રનટાઇમનો ક્રોસ-કોર સંચાર સ્તર, શેર્ડ મેમરી મલ્ટિકોર અને થ્‍રેડ-બાઉન્ડ રનટાઇમ માટે. તે દરેક કોર જોડી માટે એક દિશાબદ્ધ સિંગલ-પ્રોડ્યુસર સિંગલ-કન્સ્યુમર ચેનલ જાળવે છે, દરેક કોર માટે એક એક્સ્ટર્નલ પ્રોડ્યુસરો સમાંતર લખી શકે તેવું ઇનબોક્સ જાળવે છે, અને સ્લીપ એજ દ્વારા ક્રોસ-કોર વેકઆપ્સ નિયંત્રિત કરે છે.

ચેનલ અને ઇનબોક્સની ઉપર ત્રણ સબસિસ્ટમ પૂરી પાડવામાં આવે છે: `SockDispatcher` લિસનિંગ બાજુથી મળેલા અનબાઉન્ડ સોકેટ્સને લોડ પ્રમાણે વિવિધ કોરમાં વહેંચે છે; `SpawnHub` કોર પ્રમાણે ઇનબોક્સ બનાવે છે અને તેને worker અને client માં વિભાજિત કરે છે, `SpawnClient::spawn_on` `!Send` future ને નિર્દિષ્ટ કોર પર ચલાવવા માટે મોકલે છે; `Sharded<T>` દરેક કોર માટે સમર્પિત થ્રેડ પર `!Send` સેવા ઇન્સ્ટન્સ રાખે છે અને કોર-એક્રોસ કૉલ એન્ટ્રી પૂરી પાડે છે. `Sharded` સીધું દરેક શાર્ડની અંદરના `SpawnInbox` અને વેક સ્લોટ `WakeSlot` નો ઉપયોગ કરે છે, `SpawnHub` કે `WakeMatrix` માંથી પસાર થતું નથી. આ બધા માર્ગો માત્ર માલિકી પસાર કરે છે, ટાસ્ક સ્થિતિ શેર કરતા નથી.

## મુખ્ય લક્ષણો

- લેઝી-ઓલોકેશનવાળો દિશાગત SPSC મેટ્રિક્સ: `MeshSpscMatrix::new(core_cnt, ring_cap)` માત્ર `core_cnt²` `CachePad<LazySpscRing<T>>` હેડરો અલોકેટ કરે છે, સ્લોટ એરે પ્રથમ લેખન સાથે અલોકેટ થાય છે. કોમ્યુનિકેશન ન કરતા directional pairs અને વાપરવામાં ન આવતી diagonal ડિગનલ્સ સ્લોટ મેમરી વાપરતી નથી. `CachePad` x86_64 અને aarch64 પર 128 બાઇટ અલાઇન્ડ છે, આસપાસના directional pairs એકબીજાની cache line માટે રાઈફ કરતા નથી. મેટ્રિક્સ `!Sync` છે, `split` દરેક કોર માટે એકમાત્ર `CoreEndpoint` કાઢે છે; એન્ડપોઇન્ટ `Send` હોઈને `!Sync` છે, જે ખાતરી કરે છે કે દરેક રિંગ પર માત્ર એક producer થ્રેડ અને એક consumer થ્રેડ છે.
- સેગમેન્ટયુક્ત, બોક્સરહિત MPSC ઇનબોક્સ: `MpscInbox<T>` સીધું `hio_queue::MpscSeg<T>` માં મૂલ્યો સાચવે છે, પ્રથમ વખત કતારમાં દાખલ કરતા પહેલાં ફાળવણી કરતું નથી, સ્થિર ટ્રાફિક 64 સ્લોટ બ્લોક્સમાં પુનઃઉપયોગ થાય છે અને બે બેકઅપ બ્લોક્સ જાળવી રાખે છે, હવે દરેક સંદેશ માટે બોક્સિંગ કરતું નથી. કતારમાં દાખલ કરતી વખતે પહેલાં `pending_cnt.fetch_add(1, Release)` પછી મૂલ્ય લખે છે, સ્લીપ ધાર પરની પુનઃતપાસ પ્રકાશિત થઈ રહેલા ઘટકોને ચૂકી જતી નથી; `try_pop` લીધા પછી `fetch_sub(1, Release)`, પહેલેથી સ્થાન ધરાવતા પણ પ્રકાશિત ન થયેલા ઘટકો મળે ત્યારે ખાલી ફરવાને બદલે પાછળ હટે છે, `trim_spare` બેકઅપ બ્લોક્સ પાછા આપી શકે છે. ઉત્પાદક હેન્ડલ `MpscPush<'_, T>` અને `InboxTx<T>` `Sync` અમલમાં મૂકે છે જેથી અનેક ઉત્પાદકો સહિયારી લેખન કરી શકે, `InboxRx<T>` અને `MpscInbox` એક-બાઇટ લોક-ફ્રી વેક સ્લોટ `InboxWaker` દ્વારા શૂન્ય-પોલિંગ `recv_async` અને `drain_async` પૂરી પાડે છે.
- સ્લીપ એજ વેકઆપ: `CoreWakeGate<R>` ચાર અવસ્થાઓ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` દ્વારા બંને પાસાંને નિયંત્રિત કરે છે, સ્ટેટ મશિન `hio_queue::SleepGate` પુનઃવિનોદિત કરે છે, એક્સિક્યુટર અને અન્ય hio કોમ્પોનન્ટ્સ સાથે એક જ ડેકર એજ બંધ કરે છે. પ્રોડ્યુસર પહેલાં સંદેશ પ્રકાશિત કરે છે, `light_barrier` ચલાવ્યા પછી અવસ્થા વાંચે છે; માત્ર `CORE_SLEEPING -> CORE_PENDING` એ નાનો એજ જ `RemoteWake` ને કર્નલમાં કૉલ કરે છે, બેકએન્ડ સ્વીકાર્યા પછી `CORE_NOTIFIED` સેટ કરે છે. `CORE_PENDING` પર અથડાયેલ પ્રોડ્યુસર આ ક્લેઇમની સ્થિરતાની રાહ જુએ છે, પરિપૂર્ણ ન થયેલ ક્લેઇમને સૂચિત માનતું નથી; વેકઆપ નિષ્ફળ થતાં એજ `CORE_SLEEPING` પરત થાય, આગામી પ્રોડ્યુસર (અથવા કૉલર રિટ્રાય) ફરીથી વેકઆપ શરૂ કરે. કન્સ્યુમર `prepare_sleep` પહેલાં સ્લીપ અવસ્થામાં પ્રવેશે છે (આ કાર્ય પૂરા પ્રોસેસ લેખ બફર ફ્લશ સાથે આવે છે), પછી ક્વયુ ફરી-પરિકષણ કરે છે, ખરેખર કાર્ય ન હોય ત્યારે જ સસ્પેન્સન મંજૂર; સસ્પેન્સન પછી પાછાં આવ્યાં બાદ `finish_sleep` કૉલ કરે છે. `WakeMatrix<R>` દરેક કોર માટે એક અનુકૂલ કૅશ-લાઇન-અલિયેન્ડ ગેટ સાચવે છે, `new` દ્વારા સ્વતંત્ર રીતે સ્ટેટ બનાવી શકાય, અથવા `new_with_state` દ્વારા એક્સિક્યુટરનું `CoreState` શેર કરી શકાય.
- `!Send` future નું રિમોટ એક્ઝિક્યુશન: `SpawnClient::spawn_on` ની બાધાઓ `F: AsyncFnOnce() -> T + Send + 'static` અને `T: Send + 'static` છે, ક્લોઝરનું પર્યાવરણ અને આઉટપુટ થ્રેડ-પાર જવું પડે છે, ક્લોઝર લક્ષ્ય કોરની અંદર બનાવેલ future `!Send` હોઈ શકે છે, `Rc`, `Cell`, `RefCell` ધારણ કરી શકે છે. લક્ષ્ય કોર થ્રેડ `CoreContext` માં દાખલ થયા પછી ક્લોઝર ચલાવે છે અને `try_spawn_local` વડે future ને શેડ્યૂલ કરે છે; panic પકડાય છે અને `MeshError::TaskPanicked` માં રૂપાંતરિત થાય છે. પરિણામ `RemoteJoinHandle<T>` દ્વારા પાછું આવે છે, આ હેન્ડલ `hio_queue::Oneshot` લોક-ફ્રી સિંગલ-વેલ્યૂ ચેનલ પર આધારિત છે, લક્ષ્ય કોર પરિણામ પ્રકાશિત કરતી વખતે લોક લેતું નથી, મૂળ કોર, ત્રીજા કોર અથવા બાહ્ય એક્ઝિક્યુટરમાં રાહ જોઈ શકાય છે; હેન્ડલ કાઢી નાખવાથી માત્ર રાહ જોવાનું બંધ થાય છે, ટાસ્ક રદ થતું નથી. ટાસ્ક પહેલાં કતારમાં જોડાય પછી વેક થાય છે, તેથી `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` પાછું આપે છે: બહારનો ભાગ માત્ર કતારમાં ન જોડાયાનું સૂચવે છે, અંદરનો ભાગ કતારમાં જોડાયેલા ટાસ્કના વેકિંગ પરિણામનો અહેવાલ આપે છે. વેકિંગ નિષ્ફળ જાય ત્યારે `MeshError::WakeFailed` પાછું આવે છે, ટાસ્ક હજી ઇનબોક્સમાં છે અને હેન્ડલ માન્ય છે; કૉલર `SpawnClient::notify` વડે વેકિંગ ફરી પ્રયાસ કર્યા પછી સામાન્ય રીતે હેન્ડલ await કરીને પરિણામ મેળવે છે, ફરી મોકલવાની જરૂર નથી અને પરિણામ પણ ખોવાતું નથી.
- સમમિત શાર્ડિંગ કન્ટેનર: `Sharded<T>` દરેક કોર માટે સમર્પિત થ્રેડ પર એક `!Send` સેવા ઇન્સ્ટન્સ બનાવે છે, `invoke_on` / `invoke_on_all` / `map_reduce` કોર-એક્રોસ કૉલ કરીને પરિણામો એકત્ર કરે છે, `stop` પહેલાં કાર્યો ખાલી કરે છે પછી એક પછી એક પુનઃપ્રાપ્ત કરે છે. `invoke_on` ફક્ત એક વાર વેક મોકલે છે: ટાસ્ક તે શાર્ડના `SpawnInbox` માં લખાયા પછી, શાર્ડનું પોતાનું રૂટ વેકર એકસાથે લક્ષ્ય Future ને ચિહ્નિત કરે છે અને લૂપને વેક કરે છે; શાર્ડ લૂપ અને સ્ટોપ સિગ્નલ સમાન આંતરિક લોક-ફ્રી વેક સ્લોટ `WakeSlot` શેર કરે છે, જૂના વેકરને બદલતી વખતે ફક્ત જૂનું બોક્સ નિવૃત્ત લિંક્ડ લિસ્ટમાં લગાવે છે, સ્લોટનું વિનાશ થાય ત્યારે જ મુક્ત કરે છે. સ્ટાર્ટઅપ એન્ટ્રી ત્રણ સ્તરમાં છે: `start_with` એકમ પરિમાણ સાથે શરૂ કરે છે, `start_with_arg` દરેક કોરનું પરિમાણ સ્વીકારે છે, `start_with_enter` ડ્રાઇવર સ્થપાયા પછી વર્ક થ્રેડ જીવે ત્યાં સુધી ચાલતો એન્ટ્રી ગાર્ડ સ્થાપિત કરે છે, જે `init` અને બધા કૉલ્સને આવરી લે છે; `start_with_enter_tick` શાર્ડ એક્ઝિક્યુટરને કૉલરના રનટાઇમના ટાઇમર ટિકનો ઉપયોગ ચાલુ રાખવા દે છે. `core_cnt`, `stop` અને `stop_blocking` અનુક્રમે શાર્ડની સંખ્યા અને એસિંક્રોનસ કે સિંક્રોનસ બંધ કરવાની માહિતી આપે છે.
- સોકેટ ડિસ્પેચિંગ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` કોરની સંખ્યા, રિંગ ક્ષમતા, વેક મેટ્રિક્સ અને પસંદગી નીતિ નિશ્ચિત કરે છે, `split` દરેક કોર માટે એક `SockCorePort`, સહિયારું `Arc<CoreLoadTable>` અને `Arc<WakeMatrix<R>>` આપે છે. `CoreLoadTable` દરેક કોર માટે કેશ-લાઇન-સંરેખિત `AtomicU32` ધરાવે છે; `SelectPolicy::PowerOfTwo` ફક્ત બે ઢીલા વાંચન કરે છે અને અચળ સમયમાં લક્ષ્ય પસંદ કરે છે, `RoundRobin` પોર્ટ-ખાનગી કર્સર વાપરે છે, `LeastLoaded` રેખીય સ્કેન કરે છે; રેન્ડમ સ્રોત `fastrand::Rng` છે, બીજ કૉલર આપે છે. દરેક વિતરણમાં પહેલાં `OwnedConnGuard::acquire` લક્ષ્ય લોડ સ્લોટ પર કબજો કરે છે, રિંગ ભરાય, રદ થાય કે બંધ થાય ત્યારે એન્વલપના વિનાશ સાથે આપમેળે રોલબેક થાય છે. લક્ષ્ય કોર `try_recv_from` અથવા `drain_inbox` દ્વારા `AdoptedSock<S>` મેળવે છે, સોકેટ જીવંત રહે ત્યાં સુધી લોડ ગણતરી જળવાય છે, ગાર્ડ મુક્ત થયા પછી તે કોરની ગણતરી એક ઘટાડે છે, બીજા કોઈ કનેક્શન ન હોય તો શૂન્ય થાય છે. `dispatch_to` સીધું નિર્દિષ્ટ કોર પર મોકલે છે, `try_recv_envelope_from` ગાર્ડ સાથેનું `SockEnvelope<S>` પાછું લાવે છે; `new_from_remote_li` દરેક કોરના વેક હેન્ડલ વડે સીધું ડિસ્પેચર બનાવે છે, `load_table` / `wake_gate` / `has_pending` વર્ક થ્રેડને પૂછપરછ માટે આપે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: module declarations, crate root re-exports, crate-level documentation અને global lint constraints.
- `src/error.rs`: `MeshError` ના failure branches અને `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` અને દરેક-કોર endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` અને producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ચાર-અવસ્થા એજ અને `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` અને `hio_queue::Oneshot` પર આધારિત `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` સમમિત શાર્ડિંગ કન્ટેનર, જેમાં દરેક શાર્ડનું ઇનબોક્સ, વેક સ્લોટ, સ્ટાર્ટઅપ હેન્ડશેક, સ્ટોપ સિગ્નલ અને વર્ક થ્રેડ જીવનચક્ર સમાવે છે; વર્ક થ્રેડ સ્ટેકની નીચલી મર્યાદા રનટાઇમ જેવી જ છે.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` અને `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future ની remote execution અને કોર-બાય-કોર socket dispatch નું પૂર્ણ demo.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું પૂર્ણ runnable ઉદાહરણ `examples/spawn_dispatch.rs` નું છે:

```rust
//! વર્ક કોર પર `!Send` ફ્યુચર ચલાવો, અને મેશના કોરો વચ્ચે સોકેટો વિતરિત કરો.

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

/// ડિસ્ટન્ટ ડેરિવ્ડ વર્ક કોર સ્વીકારો.
const SPAWN_CORE: usize = 0;

/// ડિસ્પેચરને સોપવાના સોકેટોની સંખ્યા.
const CONN_CNT: usize = 16;

/// ડિસ્પેચર કવર કરતાં કોરોની સંખ્યા.
const CORE_CNT: usize = 3;

/// રિંગ કૅપાસિટી: દરેક વિતરિત સોકેટ સમાવી શકાય, ક્યુ ફૂલથી રોલબેક થતું નથી.
const RING_CAP: usize = CONN_CNT;

/// દરેક વર્ક થ્‍રેડ રાઉન્ડમાં પ્રોસેસ કરવાનાં જોબ અને ટાસ્ક બજેટ.
const BUDGET: usize = 32;

/// લિનિયર સોકેટ સિમ્યુલેશન: `Copy` નથી, તેથી વિતરણ દરમિયાન સાચાં ડિસ્ક્રિપ્ટર જેવું મૂવ થાય છે.
struct MockUnboundSock {
  /// ફાઇલ ડિસ્ક્રિપ્ટરની બદલેનો એકદૌત્વ ઓળખ.
  fd_id: usize,
}

/// સોકેટ ઓળખથી ડેરિવ્ડ ડિટર્મિનિસ્ટિક પીઅર એડ્રેસ.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// અબાઉન્ડેડ ચેનલ દ્વારા સમર્થિત વેક હેન્ડલ.
///
/// સ્લીપ ફરી-પરિકષણ અને સસ્પેન્સિયન વચ્ચે નીકળેલ વેકઆપ ક્વયુમાં રહે છે, તેથી
/// વર્ક થ્‍રેડ પહેલેથી થયેલ નોટિફિકેશન પર બ્લોક થતું નથી.
#[derive(Clone)]
struct ParkWake {
  /// સસ્પેન્ડેડ વર્ક થ્‍રેડનું વેકઆપ.
  tx: Sender<()>,
}

impl ParkWake {
  /// વર્ક થ્‍રેડ જે રાખે તે રિસીવર એન્ડ અને તેનું હેન્ડલ બનાવો.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ક્યારેય સસ્પેન્ડ ન થતો કોર માટે હેન્ડલ બનાવો.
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

/// રાહ જોતાં થ્‍રેડનું સસ્પેન્સિયન મૂકવાનું લોકલ ટાસ્ક વેકર.
struct ThreadWake {
  /// `block_on` માં બ્લોકેડ થયેલ થ્‍રેડ.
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

/// કૉલિંગ થ્‍રેડ પર `fut` ને પૂર્ણ થાય ત્યાં સુધી ડ્રાઇવ કરો.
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

/// એકલા કોર માટે ડિસ્ટન્ટ જોબ અને લોકલ ટાસ્કો ખાલી કરો, `stop` સેટ થાય ત્યાં સુધી.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` પહેલાં ક્યુમાં રહેલાં જોબો ચલાવે છે, પછી સ્લીપ ગેટનાં ફૂલ બારિયર હેઠળ
    // ઇનબોક્સ અને લોકલ ક્યુ ફરી-પરિકષણ કરે છે, પછી જ સસ્પેન્સિયન મંજૂર કરે છે.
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

/// `SPAWN_CORE` પર `!Send` ફ્યુચર ચલાવો અને પરિણામની રાહ જુઓ.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // આંતરિક પરિણામ કતારમાં જોડાયેલા ટાસ્કના વેકિંગ પરિણામનો અહેવાલ આપે છે; વેકિંગ ફરી પ્રયાસ કરવાની જરૂર પડે તો પણ હેન્ડલ માન્ય રહે છે.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // બે `Rc<Cell>` લોકલ વેરિએબલ્સ આ ફ્યુચરને `!Send` બનાવે છે; બંને માત્ર
      // વર્ક કોર પર સર્જાય છે અને વપરાય છે, ક્યારેય કૉલિંગ થ્‍રેડ પર નહીં.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // સસ્પેન્ડેડ વર્ક થ્‍રેડને મુક્ત કરો, જેથી તેનું લૂપ સ્ટોપ ફ્લેગ જોઈ શકે.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ટૂ-રેન્ડમ સેલેક્શન દ્વારા સિમ્યુલેટેડ સોકેટો વિતરિત કરો, અને લોડ રિલીઝ ચકાસો.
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

  // કોર 0 એકસેપ્ટર તરીકે કાર્ય કરે છે: દરેક સોકેટ ટૂ-રેન્ડમ
  // પોલિસીથી પસંદ થાય છે, અને લક્ષ કોરની દિશાબદ્ધ રિંગ દ્વારા ખસેડાય છે.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // દરેક પોર્ટ પોતાનાં કોરને મોકલવાનાં સોકેટો ખાલી કરે છે.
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

  // સ્વીકૃત સોકેટો ફેંકવાથી બધાં ગાર્ડ્સ મુક્ત થાય છે, અને લોડ ટેબલ શૂન્ય થાય છે.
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

## ડિઝાઇન પ્રસંગ

ક્રોસ-કોર સંચારમાં બે સામાન્ય પદ્ધતિઓ છે: એક ગ્લોબલ ક્યુ શેર કરવી, અથવા દરેક કોર જોડી માટે સ્વતંત્ર ચેનલ ઊભી કરવી. ગ્લોબલ ક્યુ માટે ગ્લોબલ સિંક્રોનિઝેશન જોઈએ, કોરો વધુ હોય ત્યારે કંટેન્શન વધુ; સ્વતંત્ર ચેનલો કંટેન્શનને એક જ કોર જોડી સુધી સીમિત કરે છે, પણ `core_cnt²` રિંગોનાં સ્લૉટ મેમરી વાસ્તવિક કૉમ્યુનિકેશન કરતાં ઘણું વધુ હોઈ શકે. `hio_mesh` સ્વતંત્ર ચેનલોનો લૉક-ફ્રી ગુણધર્મ જાળવે છે, એસલાઈ યાદશક્તિ અલોકેશનને પ્રથમ લેખ સુધી પછીથી કરે છે: ફિક્સ્ડ કોસ્ટ માત્ર `core_cnt²` રિંગ હેડ્સ અને `core_cnt` વેક ગેટ્સ છે, વાસ્તવિક કોસ્ટ સક્રિય ડાયરેક્ટેડ જોડીઓ સાથે વધે છે. આઇડલ કોર જોડીઓ કોઈ સ્લૉટ અલોકેટ નથી કરતી, કોઈ કૅશ-લાઇન કંટેન્શન ઉભું નથી કરતી.

સ્લીપ એજ ડિઝાઇન બંને પાસાંની ખર્ચ-અસમાનતા તરફ આધારિત છે. પ્રોડ્યુસર દરેક સંદેશ પર માત્ર એક `light_barrier` અને એક સ્ટેટ રિડ કરે છે, `CORE_RUNNING` અથવા `CORE_NOTIFIED` લક્ષ સિસ્ટમ કૉલ ઉભું નથી કરતું; કન્સ્યુમર દરેક સસ્પેન્સન પર માત્ર એક `heavy_barrier` કરે છે, અને સ્લીપ સ્ટેટમાં પ્રવેશ પછી ક્વયુ ફરી-પરિકષણથી લોસ્ટ વેકઆપ વિન્ડો બંધ કરે છે. માત્ર `CORE_SLEEPING` થી `CORE_PENDING` ક્લેઇમ કરેલ પ્રોડ્યુસર જ બેકએન્ડ વેકઆપ કૉલ કરે છે, બેકએન્ડ સ્વીકાર્યા પછી `CORE_NOTIFIED` પ્રકાશિત કરે છે; નિષ્ફળતા પર `CORE_SLEEPING` પરત, પછીનાં પ્રોડ્યુસરોનું નોટિફિકેશન આ વેકઆપ ફરીથી શરૂ કરે છે. `CORE_PENDING` ઇન-ફ્લાઈટ ક્લેઇમ પર અથડાયેલ પ્રોડ્યુસર તેની સ્થિરતાની રાહ જુએ છે, તેથી "ક્લેઇમ કરાયું પરિપૂર્ણ ન થયું" એવો એજ "સૂચિત" માનવાનું નથી. ગેટ્સ કોર-પ્રતિ અલગ કૅશ-લાઇનમાં ભરાય છે, એક પ્રોડ્યુસરનું નોટિફિકેશન પડોશી કોરની સ્લીપ સ્ટેટને ઇન્વેલિડેટ નથી કરતું.

સોકેટ placement quadratic random selection વાપરે છે: દરેક વારે માત્ર બે core ની relaxed count વાંચીને હળવું પસંદ કરવામાં આવે છે, global lock જોઈતું નથી, નાબાહંકુ core ની atomic snapshot પણ જોઈતી નથી. `CoreLoadTable` ના counters સ્વતંત્ર છે, selection પરિણામ માત્ર placement hint છે synchronization point નહીં; સચોટતા `OwnedConnGuard` દ્વારા ખાતરી કરવામાં આવે છે, ring full, cancel અને close બધી envelope drop પર એક વાર precise rollback થાય છે. Selector state port સાથે આ core પર રહે છે, `PowerOfTwo` અને `RoundRobin` constant time છે, `LeastLoaded` linear scan છે.
