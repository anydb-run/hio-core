# hio_mesh

Tabaka la mawasiliano kati ya viini la runtime ya hio, linalolenga viini vingi vinavyoshiriki kumbukumbu na runtime inayofungwa kwa thread. Hudumisha chaneli moja yenye mwelekeo ya mzalishaji mmoja na mtumiaji mmoja kwa kila jozi ya viini, kikasha kimoja kwa kila kiini ambacho wazalishaji wa nje wanaweza kuandika kwa wakati mmoja, na huratibu uamsho kati ya viini kwa kutumia ukingo wa usingizi.

Juu ya chaneli na kikasha hutoa mifumo mitatu midogo: `SockDispatcher` husambaza soketi ambazo hazijafungwa zilizopokelewa upande wa kusikiliza kwa msingi kulingana na mzigo; `SpawnHub` huunda kikasha kwa kila msingi na kukigawanya kuwa worker na client, `SpawnClient::spawn_on` huwasilisha `!Send` future kwa msingi uliobainishwa ili itekelezwe; `Sharded<T>` humiliki nakala moja ya huduma `!Send` kwa kila msingi kwenye thread yake maalum, na hutoa kiingilio cha wito wa msingi-mwingine. `Sharded` hutumia moja kwa moja `SpawnInbox` ya ndani ya kila kipande na eneo la kuamsha `WakeSlot`, bila kupitia `SpawnHub` au `WakeMatrix`. Njia hizi zote huhamisha umiliki tu, hazishiriki hali ya kazi.

## Sifa za msingi

- Matriki ya kielekezo ya SPSC inayogawiwa kwa maelekezo: `MeshSpscMatrix::new(core_cnt, ring_cap)` inagawa tu vichwa vya `core_cnt²` vya `CachePad<LazySpscRing<T>>`, mizunguko ya nafasi inagawiwa tu kwaandikisho la kwanza. Jozi za kielekezo zisizozungumza na mstari mshali usiutumiki hazichukui kumbukumbu ya nafasi. `CachePad` ina usawazisho wa baibu 128 kwa x86_64 na aarch64, jozi za kielekezo zinazosikubaliana hazidangani mstari wa kumbukumbu. Matriki ni `!Sync`, `split` inavuta `CoreEndpoint` ya kipekee kwa kila kiini; ncha ni `Send` lakini `!Sync`, inahakikisha kila mzunguko una mtengenezi mmoja na mteja mmoja.
- Kikasha cha MPSC cha sehemu bila sanduku: `MpscInbox<T>` huhifadhi thamani moja kwa moja kwa `hio_queue::MpscSeg<T>`, haitengi kitu kabla ya kuingiza kwa mara ya kwanza, mtiririko thabiti hutumia tena vitalu vya nafasi 64 na kuhifadhi vitalu viwili vya akiba, na haifanyi sanduku kwa kila ujumbe tena. Kuingiza hufanya kwanza `pending_cnt.fetch_add(1, Release)` kisha kuandika thamani, ukaguzi upya wa ukingo wa usingizi hautakosa elementi inayochapishwa; `try_pop` baada ya kutoa hufanya `fetch_sub(1, Release)`, inapokutana na elementi iliyochukua nafasi lakini haijachapishwa hurudi nyuma badala ya kuzunguka bure, `trim_spare` inaweza kurudisha kitalu cha akiba. Kishikio cha mzalishaji `MpscPush<'_, T>` na `InboxTx<T>` hutekeleza `Sync` ili kuunga mkono uandishi shirikishi wa wazalishaji wengi, `InboxRx<T>` na `MpscInbox` kupitia eneo la kuamsha lisilo na kufuli la baiti moja `InboxWaker` hutoa `recv_async` na `drain_async` zisizo na uchunguzi wa mara kwa mara.
- Uamsho wa ukingo wa usingizi: `CoreWakeGate<R>` huratibu pande mbili kwa hali nne `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mashine ya hali hutumia tena `hio_queue::SleepGate`, na hufunga ukingo huo huo wa Dekker pamoja na mtekelezaji na vipengele vingine vya hio. Mzalishaji huchapisha ujumbe kwanza, hufanya `light_barrier` kisha husoma hali; ni ukingo mwembamba wa `CORE_SLEEPING -> CORE_PENDING` pekee unaoita `RemoteWake` kuingia kwenye kernel, na hali huwekwa `CORE_NOTIFIED` tu baada ya backend kukubali. Mzalishaji anayekutana na `CORE_PENDING` husubiri dai hili litulie, na hatachukulia dai ambalo halijawasilishwa kama arifa; uamsho ukishindikana, ukingo hurudishwa kwenye `CORE_SLEEPING`, na mzalishaji anayefuata (au mwita anajaribu tena) huanzisha upya uamsho. Mtumiaji `prepare_sleep` huingia kwanza kwenye hali ya usingizi (operesheni hii inaflush kiotomatiki buffer zote za uandishi za mchakato mzima), kisha hukagua upya foleni; huruhusiwa kusimamishwa tu ikiwa hakika hakuna kazi; baada ya kusimamishwa kurudi, huita `finish_sleep`. `WakeMatrix<R>` huhifadhi lango moja huru lililooanishwa na mstari wa cache kwa kila kiini; linaweza kuunda hali yake huru kwa `new`, au kushiriki `CoreState` ya mtekelezaji kwa `new_with_state`.
- Utekelezaji wa mbali wa `!Send` future: kikwazo cha `SpawnClient::spawn_on` ni `F: AsyncFnOnce() -> T + Send + 'static` na `T: Send + 'static`, mazingira ya closure na matokeo yanahitaji kuvuka thread, future inayoundwa na closure ndani ya msingi lengwa inaweza kuwa `!Send`, inaweza kumiliki `Rc`, `Cell`, `RefCell`. Msingi lengwa hutekeleza closure baada ya thread kuingia `CoreContext`, na kupanga future kwa `try_spawn_local`; panic hukamatwa na kubadilishwa kuwa `MeshError::TaskPanicked`. Matokeo hurudishwa kupitia `RemoteJoinHandle<T>`, kishikio hiki kinategemea chaneli ya thamani moja isiyo na kufuli `hio_queue::Oneshot`, msingi lengwa hauweki kufuli wakati wa kuchapisha matokeo, inaweza kusubiriwa kwenye msingi asili, msingi wa tatu au kitekelezaji cha nje; kutupa kishikio huondoa tu kusubiri, hakughairi kazi. Kazi huingizwa kwanza kisha kuamshwa, `spawn_on` kwa hiyo hurudisha `(RemoteJoinHandle<T>, Result<()>)`: safu ya nje inaonyesha tu haijaingizwa, safu ya ndani huripoti matokeo ya kuamsha ya kazi iliyoingizwa. Kuamsha kunaposhindikana hurudisha `MeshError::WakeFailed`, kazi bado iko kwenye kikasha, kishikio bado ni halali, mpigaji simu kwa `SpawnClient::notify` akijaribu tena kuamsha kisha akiendelea await kishikio kupata matokeo, hakuna haja ya kuwasilisha tena, na matokeo hayatapotea.
- Kontena la vipande linganifu: `Sharded<T>` huunda nakala moja ya huduma `!Send` kwa kila msingi kwenye thread maalum, `invoke_on` / `invoke_on_all` / `map_reduce` huita msingi-mwingine na kukusanya matokeo, `stop` huondoa kazi kwanza kisha kukusanya moja baada ya nyingine. `invoke_on` hutuma kuamsha mara moja tu: baada ya kazi kuandikwa kwenye `SpawnInbox` ya kipande hicho, kiamsha msingi cha kipande chenyewe huweka alama kwenye Future lengwa na kuamsha mzunguko kwa wakati mmoja; mzunguko wa kipande na ishara ya kusimama hushiriki eneo moja la ndani la kuamsha lisilo na kufuli `WakeSlot`, wakati wa kubadilisha kiamsha cha zamani sanduku la zamani huwekwa tu kwenye orodha ya wastaafu, na kuachiliwa hadi eneo likiharibiwa. Kiingilio cha kuanzisha kina ngazi tatu: `start_with` huanzisha kwa kigezo cha kitengo, `start_with_arg` hupokea kigezo cha kila msingi, `start_with_enter` baada ya kiendeshi kuundwa husakinisha mlinzi wa kuingia anayeishi na thread ya kazi hadi kutoka, unaofunika `init` na miito yote; `start_with_enter_tick` huifanya kitekelezaji cha vipande kitumie alama ya muda ya runtime ya mpigaji simu. `core_cnt`, `stop` na `stop_blocking` huuliza mtawalia idadi ya vipande na kufunga kwa njia isiyolingana au linganifu.
- Usambazaji wa soketi: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` hufunga idadi ya msingi, uwezo wa mzunguko, matriki ya kuamsha na sera ya kuchagua, `split` hutoa kwa kila msingi `SockCorePort` moja, `Arc<CoreLoadTable>` inayoshirikiwa na `Arc<WakeMatrix<R>>`. `CoreLoadTable` ina kwa kila msingi `AtomicU32` iliyooanishwa na mstari wa akiba; `SelectPolicy::PowerOfTwo` hufanya tu usomaji wa kulegea mara mbili na kuchagua lengo kwa muda usiobadilika, `RoundRobin` hutumia kielekezi cha faragha cha bandari, `LeastLoaded` huchanganua kwa mstari; chanzo cha nasibu ni `fastrand::Rng`, mbegu hutolewa na mpigaji simu. Kila usambazaji kwanza kwa `OwnedConnGuard::acquire` huchukua eneo la mzigo lengwa, mzunguko ukijaa, kughairiwa au kufungwa hurejea nyuma kiotomatiki pamoja na uharibifu wa bahasha. Msingi lengwa kwa `try_recv_from` au `drain_inbox` hupata `AdoptedSock<S>`, hesabu ya mzigo hudumu wakati soketi ikiwa hai, baada ya mlinzi kuachiliwa hesabu ya msingi huo hupungua kwa moja, na inakuwa sifuri bila miunganisho mingine. `dispatch_to` huwasilisha moja kwa moja kwa msingi uliobainishwa, `try_recv_envelope_from` hurudisha `SockEnvelope<S>` yenye mlinzi; `new_from_remote_li` huunda kisambazaji moja kwa moja kwa kishikio cha kuamsha cha kila msingi, `load_table` / `wake_gate` / `has_pending` ni kwa thread ya kazi kuuliza.

## Mpangilio wa Faili

- `src/lib.rs`: maagizo ya moduli, matokeo ya rasmi ya mzizi wa crate, maelezo ya kiwango cha crate na vikwazo vya kielekeo za kijamii.
- `src/error.rs`: tawi za kushindwa za `MeshError` na jina la `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` na ncha ya kila kiini `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` na chanya cha mtengenezi `MpscPush`.
- `src/wake.rs`：`CoreWakeGate` ukingo wa hali nne na `WakeMatrix`.
- `src/spawn.rs`：`SpawnHub`, `SpawnClient`, `SpawnWorker` na `RemoteJoinHandle` inayotegemea `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` kontena la vipande linganifu, likiwa na kikasha cha kila kipande, eneo la kuamsha, makubaliano ya kuanzisha, ishara ya kusimama na mzunguko wa maisha ya thread ya kazi; kikomo cha chini cha rafu ya thread ya kazi kinalingana na runtime.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` na `SelectPolicy`.
- `examples/spawn_dispatch.rs`: maonyesho kamili ya kutumwa mbere wa `!Send` future na usambazaji wa kizindulizo kwa kila kiini.

## Matumizi na Kiolesura

Mfano kamili unaotendeka unaofuata unalingana na `examples/spawn_dispatch.rs`:

```rust
//! Endesha future `!Send` kwenye kiini cha kazi, na usambaze soketi kati ya viini vya mesh.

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

/// Kiini cha kazi kinachopokea uundaji wa mbali.
const SPAWN_CORE: usize = 0;

/// Idadi ya soketi zinazokabidhiwa kwa msambazaji.
const CONN_CNT: usize = 16;

/// Idadi ya viini vinavyofunikwa na msambazaji.
const CORE_CNT: usize = 3;

/// Uwezo wa mduara: kila soketi inayosambazwa inaweza kutoshea, haitarudishwa nyuma kwa sababu ya foleni kujaa.
const RING_CAP: usize = CONN_CNT;

/// Bajeti ya kazi na majukumu yanayoshughulikiwa na thread ya kazi kwa kila raundi.
const BUDGET: usize = 32;

/// Soketi ya mfano ya mstari: si `Copy`, kwa hivyo husogea kama deskripta halisi inaposambazwa.
struct MockUnboundSock {
  /// Kitambulisho cha kipekee kinachochukua nafasi ya deskripta ya faili.
  fd_id: usize,
}

/// Anwani ya mwenzake inayotokana kwa njia ya uhakika kutoka kitambulisho cha soketi.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Kishikio cha uamsho kinachoungwa mkono na chaneli isiyo na kikomo.
///
/// Uamsho unaotolewa kati ya ukaguzi upya wa usingizi na kusimamishwa hubaki kwenye foleni, kwa hivyo
/// thread ya kazi haitazuiliwa na arifa ambayo tayari imetokea.
#[derive(Clone)]
struct ParkWake {
  /// Amsha thread ya kazi iliyosimamishwa.
  tx: Sender<()>,
}

impl ParkWake {
  /// Unda upande wa kupokea unaomilikiwa na thread ya kazi pamoja na kishikio kinacholingana.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Unda kishikio kwa kiini kisichosimamisha kamwe.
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

/// Kiamshaji cha kazi cha ndani kinachofungua thread inayosubiri.
struct ThreadWake {
  /// Thread inayozuiwa ndani ya `block_on`.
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

/// Endesha `fut` kwenye thread inayotoa wito hadi kukamilika.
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

/// Ondoa kazi zote zilizoundwa na majukumu ya ndani kwa kiini kimoja hadi `stop` iwekwe.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` kwanza huendesha kazi zilizopangwa kwenye foleni, kisha chini ya kizuizi kamili cha lango la usingizi
    // hukagua upya kikasha na foleni ya ndani, ndipo huruhusu kusimamishwa.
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

/// Endesha future `!Send` kwenye `SPAWN_CORE` na subiri matokeo.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Matokeo ya safu ya ndani huripoti matokeo ya kuamsha ya kazi iliyoingizwa; hata ikihitajika kujaribu tena kuamsha, kishikio bado ni halali.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Vigezo viwili vya ndani vya `Rc<Cell>` hufanya future hii kuwa `!Send`; vyote viwili ni tu kwenye
      // kiini cha kazi hivyo huundwa na kutumika, kamwe si kwenye thread inayotoa wito.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Fungua thread ya kazi iliyosimamishwa ili mzunguko wake uone alama ya kusimama.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Sambaza soketi za mfano kwa chaguo nasibu za nguvu mbili, na uangalie kutolewa kwa mzigo.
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

  // Kiini 0 hufanya kama mpokeaji: kila soketi kwa chaguo nasibu cha nguvu mbili
  // huchaguliwa na sera, na kusogea kupitia mduara wenye mwelekeo wa kiini lengwa.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Kila mlango humimina soketi zinazokwenda kwenye kiini chake.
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

  // Kutupa soketi zilizokubaliwa hufungua walinzi wote, na kuweka jedwali la mzigo sufuri.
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

## Mazingira ya muundo

Mawasiliano kati ya viini yana njia mbili za kawaida: kushiriki foleni moja ya kimataifa, au kuunda chaneli huru kwa kila jozi ya viini. Foleni inayoshirikiwa inahitaji ulandanishi wa kimataifa; kadiri viini vinavyoongezeka ndivyo ugomvi unavyozidi. Chaneli huru hupunguza ugomvi kati ya jozi moja ya viini, lakini kumbukumbu ya nafasi za `core_cnt²` mduara inaweza kuzidi kwa mbali kiasi halisi cha mawasiliano. `hio_mesh` huhifadhi sifa isiyo na lock ya chaneli huru, na wakati huo huo kuchelewesha ugawaji wa nafasi hadi uandikaji wa kwanza: gharama isiyobadilika ni vichwa `core_cnt²` vya mduara na `core_cnt` milango ya uamsho pekee; gharama halisi hukua kulingana na jozi elekezi zinazofanya kazi. Jozi za viini zisizofanya kazi hazitengi nafasi, wala hazizalishi ugomvi wa mstari wa cache.

Muundo wa ukingo wa usingizi unalenga gharama zisizolingana za pande mbili. Mzalishaji hufanya `light_barrier` moja na usomaji mmoja wa hali kwa kila ujumbe; lengo lililo `CORE_RUNNING` au `CORE_NOTIFIED` halianzishi mwito wa mfumo; mtumiaji kwa kila kusimamishwa hufanya `heavy_barrier` moja tu, na hutumia ukaguzi upya wa foleni baada ya kuingia hali ya usingizi kufunga dirisha la uamsho uliopotea. Ni mzalishaji anayedai kutoka `CORE_SLEEPING` hadi `CORE_PENDING` pekee anayeita uamsho wa backend; backend ikikubali ndipo huchapisha `CORE_NOTIFIED`; ikishindikana, ukingo hurudishwa kwenye `CORE_SLEEPING`, na arifa ya mzalishaji anayefuata itaanzisha upya uamsho huu. Mzalishaji anayekutana na dai la `CORE_PENDING` lililo safarini husubiri litulie kwanza ndipo aamue, kwa hivyo hakutakuwa na ukingo unaochukuliwa kama umearifiwa ingawa umedaiwa lakini haujawahi kuwasilishwa. Lango hilo hujazwa nafasi ya mstari wa cache kwa kila kiini kivyake; arifa ya mzalishaji mmoja haitafanya hali ya usingizi ya kiini jirani kuwa batili.

Uwekaji wa kizindulizo unatumia uchaguzi wa nasibu wa pili: kila wakati inasoma tu hesabu mbili za viini vinavipumzika na kuchagua nyepesi zaidi, hakuhitaji nguzo ya jumla, wala haitaki picha ya atomiki ya viini vyote. Hesabu za `CoreLoadTable` zote ziko huru, matokeo ya uchaguzi ni tawuni tu ya uwekaji si point ya usawazisho; usahihi halisi unahakikishwa na `OwnedConnGuard`, mzunguko umejaa, ukatauzi na ukuruzi zote zinarudi mahali pamoja moja wakati wa kutoroka envleupe. Hali ya mchaguzi inabaki na kila kiini cha mstari mwingine hiki, `PowerOfTwo` na `RoundRobin` ni muda wa kizidisho, `LeastLoaded` ni kuzungusha mstari.
