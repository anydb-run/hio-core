# hio_mesh

Couigs eadar-chridh aig ùine-gnìochar hio, airson iomairt chridh-iolraich le cuimhne roinnte agus ùine-gnìochar ceangailte-rèidh. Thèid slighe stiùireach aon-ghineadair aon-chleachdaiche a ghleidheadh airson gach phàir de chridden, bogsa a-steach a ghabhas gineadair taobh a-muigh sgrìobhadh co-thàmaichte a dhèanamh ann, is oir-sleibhe airson smuigheadh eadar-chridh a cho-chruinneachadh.

Tha trì fo-shiostaman gan toirt seachad thar nan seannal agus nan bogsa-thugaidh: tha `SockDispatcher` a' sgaoileadh nan socaidean neo-bhannaichte a gheibhear air an taobh-èisteach eadar na cridhean a rèir an iuchrachd; tha `SpawnHub` a' togal bogsa-thugaidh air gach cridhe agus ga roinneadh eadar worker is client; tha `SpawnClient::spawn_on` a' lìbhrigeadh `!Send` futures gu cridhe-amas airson an cur an gnìomh; tha `Sharded<T>` a' cumail dàimh aon `!Send` eisimpleir-seirbheis air snàithlean pearsanta airson gach cridhe, agus a' toirt seachad a-staighean gairm eadar chrìochan cridhe. Tha `Sharded` a' cleachdadh `SpawnInbox` agus slaod-fas `WakeSlot` a-staigh gach pìos gu dìreach, gun dhol tro `SpawnHub` no `WakeMatrix`. Tha nan slighean sin uile a' seachnadh ùine stèidh a-mhàin, gun staid tasgaidh a roinn.

## Prìomh-charactaran

- Matraig SPSC stiùirichte le sgaradh leagmail: `MeshSpscMatrix::new(core_cnt, ring_cap)` a' sgaradh `core_cnt²` ceann `CachePad<LazySpscRing<T>>` a-mhàin, chan eil slighe nan slots air a sgaradh ach aig a' chiad sgrìobhadh. Cha cheannaich càbaillean gun chòmhdhal is loidhnichean dìagonal nach eil air an cleachdadh cuimhne slot. Bidh `CachePad` air a shuidheachadh a-rèir 128 byte air x86_64 is aarch64, chan eil càbaillean còmhla a' sabaid air sreacan cache. Tha an matraig `!Sync`, `split` a' gearradh `CoreEndpoint` sònraichte a-rèir teasa; tha an ceann `Send` ach `!Sync`, a' dèanamh cinnteach gu bheil aon thread gineadair is aon thread cluantair anns gach fàire.
- Bogsa-thugaidh MPSC roinneil gun-bhosg: tha `MpscInbox<T>` a' cumail luachan gu dìreach le `hio_queue::MpscSeg<T>`, gun chosgais earrachaidh mus tèil an cur a-steach a' chiad uair; tha an sruth seasmhach a' re-cleachdadh bloc 64 slaod agus a' cumail dà bhloc cùl-fhaisg, gun a bhith a' cur gach teachdaireachd ann an bosgairt. Tha an cur a-steach a' tòach le `pending_cnt.fetch_add(1, Release)` mus tèil an luach sgrìobh, chan eil ath-sgrùdadh o chionn an a'cadail a' dol thairis air eileamaid aig an urair fhoillseachaidh; tha `try_pop` a' cur `fetch_sub(1, Release)` an dèidh a bhith ga tharraing a-mach, a' toirt air falbh seach spùinseachadh nuair a lorgar eileamaid aig a bheil àite ann ach nach eil air a fhosgladh, faodar bloc cùl-fhaisg a thairgiseach le `trim_spare`. Tha na cluiche `MpscPush<'_, T>` agus `InboxTx<T>` a' cur a-steach `Sync` airson sgrìobhadh co-roinneil iomadh-thagraiche, tha `InboxRx<T>` agus `MpscInbox` a' toirt seachad `recv_async` agus `drain_async` gun spùinseachadh tro slaod-fas gun-luasg aon-bhuid `InboxWaker`.
- Smuigheadh oir-sleibhe: bidh `CoreWakeGate<R>` a' cleachdadh ceithir stàitean — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` — airson gach taobh a cho-chruinneachadh, a' cur a-steach stàit-mhìne `hio_queue::SleepGate`, a' cumail oir-sleibhe Dekker aon-seo leis an gineadair is le pàirtean eile hio. Bidh an gineadair a' foillseachadh an teachdar an toiseach, a' dèanamh `light_barrier` is an uair sin a' leughadh stàit; chan eil ach an oir àrd `CORE_SLEEPING -> CORE_PENDING` a' gairm `RemoteWake` a-steach don kernel, is `CORE_NOTIFIED` air a shuidheachadh is a' chùil-rèidh a' gabhail ris. Bidh gineadair a' bualadh `CORE_PENDING` a feàrm airson an t-sealbhachaidh a shuidheachadh, gun a bhith a' meas sealbhachadh gun a bhith air a lìbhrigeadh mar air a chur an cèill; ma thilleas smuigheadh, tilleas an oir gu `CORE_SLEEPING`, is bidh an gineadair nas fhaisge (no ath-ghiùlan an neach-chuir) a' tòiseachadh smuigheadh a-rithist. Bidh `prepare_sleep` an cleachdaiche a' dol a-steach don stàt-sleibhe an toiseach (le ùrachadh buailt-eusag sgrìobhaidh air a' phròiseas gu lèir), an uair sin a' suidheachadh an tasgairt, is suidheachadh ceadaichte chan eil ach ma tha obair gu dearbh ann; an dèidh tilleadh suidh, bidh `finish_sleep` air a chur an gnìomh. Bidh `WakeMatrix<R>` a' cumail oir-sleibhe sreath-còcachaidh aon-seo airson gach cridh, faodar a chruthachadh le `new` no le `new_with_state` a' roinn `CoreState` an gineadair.
- Cur an gnìomh `!Send` futures air astar: tha na crìochan aig `SpawnClient::spawn_on` mar `F: AsyncFnOnce() -> T + Send + 'static` agus `T: Send + 'static`, feumaidh an dùinte agus an toradh cros-snàithlean, faodaidh an future a thogras taobh a-staigh a' chridhe-ama a bhith `!Send`, a' cumail `Rc`, `Cell`, `RefCell`. Tha an cridhe-amas a' cur an gnìomh an dùinte an dèidh don snàithlean a-steach a dh'fhaighinn gu `CoreContext`, agus a' stiùireadh an future le `try_spawn_local`; tha panic air a ghabhail agus air a thionndadh gu `MeshError::TaskPanicked`. Tha an toradh air a thilleadh tro `RemoteJoinHandle<T>`, tha an cluiche seo stèidhte air seannal luach-aon gun-luasg `hio_queue::Oneshot`, chan eil luach a' cur an gnìomh nuair a dh'fhoillseachas an cridhe-amas an toradh, faodar a chadal san a' chiad chridhe, san treas cridhe, no ann an seilbhichear a-muigh; chan eil dol à sealladh a' chlùig ach a' toirt air falbh an fheithimh, gun tasgaidh a chur dheth. Tha an tasgaidh air a cur a-steach an toiseach, an uair sin air a chur suas, air adhart tha `spawn_on` a' tilleadh `(RemoteJoinHandle<T>, Result<()>)`: tha an t-asgaidh a-muigh a' sealltainn nach deach a-steach don sgrìobh a-mhàin, tha an t-asgaidh a-staigh a' tabhann toradh a' chur suas airson an tasgaidh a chaidh a-steach. Nuair a thilleas `MeshError::WakeFailed` air an cur suas a dhìte, tha an tasgaidh fhathast sa bhogsa-thugaidh, tha an cluiche fhathast dligheach, bidh an t-ùidhear a' feuchd air a chur suas a-rithist le `SpawnClient::notify` agus a' feitheamh ris a' chlùig mar an àbhaist gus an toradh fhaighinn, gun feum ath-lìbhrigeadh, chan eil an toradh a-chailltean.
- Aonad sgeiltings simmetric: bidh `Sharded<T>` a' togail eisimpleir seirbheis `!Send` air fad air snàithlean sònraichte do gach niùclas; tha `invoke_on` / `invoke_on_all` / `map_reduce` a' cur iarrtasan eadar niùclasan agus a' cruinneachadh nan toraidhean; tha `stop` a' falamhaich na dualchan an toiseach agus an uair sin a' glanadh aon ri aon. Tha `invoke_on` a' cur aon chumhachd fhasaidh a-mach a-mhàin: an dèidh an dualchas a sgrìobhadh do `SpawnInbox` an sgillinn, bidh an t-asgairt-fhasaidh fèin-fhèin a' comharrachadh an Future agus a' cur an tasgaidh fèin ann aig an aon àm; tha cearcall an sgeiltings agus comharra an stad a' co-roinn an aon slot-casg a-staigh gun luath `WakeSlot`, nuair a thèid an t-asgairt fhasaidh a' chùil a chur an àite, chan eil ach an sean-bhos a' cur ri sgeòlaireachd reireachd, a' feannaint gun tèid an slot a dhìol mus tèid a leigeil ma sgaoil. Tha an clàr-thòiseachaidh ann an trì ìrean: tha `start_with` a' tòiseachadh le paramadair aonaid, tha `start_with_arg` a' gabhail paramadairean gach niùclais, tha `start_with_enter` a' cur ciste-tòiseachaidh ri làimh an dèidh an draibhear a bhith air a stèidheachadh, a' còmhdach `init` agus gach iarrtas; tha `start_with_enter_tick` a' leigeil leis an t-sgillinn-chur an gnìomh a chleachdadh an tomhas-luaidh an draibheir. Tha `core_cnt`, `stop` agus `stop_blocking` a' sgrùdadh àireamh nan sgeiltings agus dhùnadh asynch no sync.
- Sgaoileadh soiseidean: bidh `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` a' sèideachadh àireamh nan niùclasan, comas an cearcail, matrix fhasaidh agus poileasaidh roghainn; bidh `split` a' toirt `SockCorePort` aon ri aon do gach niùclas, `Arc<CoreLoadTable>` co-roinnte agus `Arc<WakeMatrix<R>>`. Tha `CoreLoadTable` a' toirt `AtomicU32` co-thaobhach ri loidhne cache do gach niùclas; tha `SelectPolicy::PowerOfTwo` a' dèanamh dà lughdaiche sgaoilte agus a' taghadh an t-amas ann an àm seasmhach, bidh `RoundRobin` a' cleachdadh cuiseal prìobhaideach an phòrtaid, bidh `LeastLoaded` a' sganadh gu sreathach; is e `fastrand::Rng` an tùs nasionnta, le sìol air a thoileachadh leis an neach a tha a' cur an iarrtasis. Aig gach sgaoileadh, bidh `OwnedConnGuard::acquire` a' gabhail an slot-lùd amasan an toiseach; nuair a bhios an cearcall làn, air tarrainn air ais no air dhùnadh, bidh e a' dol air ais gu fèin-obrachadh nuair a thèid an cuibhle a dhìol. Bidh an niùclas-amas a' faighinn `AdoptedSock<S>` tro `try_recv_from` no `drain_inbox`; bidh an t-àireamh lùd a' fanail beò fad an soiseid, an dèidh an ciste a bhith air a leigeil ma sgaoil bidh an t-àireamh a' niùclais sin air a lughdachadh aig aon, agus a' tilleadh gu neoni chan eil ceangal eile ann. Bidh `dispatch_to` a' cur gu dìreach chun an niùclais shònraichte, bidh `try_recv_envelope_from` a' toirt air ais `SockEnvelope<S>` le ciste; bidh `new_from_remote_li` a' togail an t-sgaoilair gu dìreach le làmh-fhasaidh gach niùclais, bidh `load_table` / `wake_gate` / `has_pending` a' toirt cothrom do shnàithlean obrach a sgrùdadh.

## Suidheachadh faidhle

- `src/lib.rs`: Seanchadas modull, ath-eadar-mhaisg air fùinneag crate, doca aig ìre crate is crìochan lint farsaing.
- `src/error.rs`: Branntachan fàilligeadh gach aon de `MeshError` is abhaileas `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` is ceann-latha gach teasa `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` is làimh-sgrìobhaidh a' gineadair `MpscPush`.
- `src/wake.rs`: oir-sleibhe ceithir stàit `CoreWakeGate` is `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` is `RemoteJoinHandle` stèidhte air `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` aonad sgeiltings simmetric, a' gabhail a-steach bogsaidh gach sgillinn, slot fhasaidh, mothan tòiseachaidh, comharra stad agus cìche-beatha shnàithlean obrach; is e an t-ìre as ìsle air an t-sreath shnàithlean obrach an aon rud ris an t-runas.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` is `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Taisbeanadh slàn a' cur `!Send` future gu theas eile is a' sgaradh soicsean a-rèir teasa.

## Cleachdadh is eadar-aghaidh

Tha an eisimpleir slàn rianachail fo dheas a' freagairt ri `examples/spawn_dispatch.rs`:

```rust
//! Ruit `!Send` future air cridh-obrachaidh, agus socaidean a sgaoileadh eadar cridden a' mhesh.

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

/// Gabh cridh-obrachaidh a chaidh a ghineadh air fad.
const SPAWN_CORE: usize = 0;

/// Àireamh socaidean air an cur don sgaoiliche.
const CONN_CNT: usize = 16;

/// Àireamh chridh air an còmhdach leis an sgaoiliche.
const CORE_CNT: usize = 3;

/// Cumachd an fhàisg: gach socaid air a sgaoileadh a ghabhail, gun tillteas ma tha an cuaird làn.
const RING_CAP: usize = CONN_CNT;

/// Buileas gnothach is tasgairt air an deala do rèidh-obrachaidh gach cuairt.
const BUDGET: usize = 32;

/// Socaid shreathach a tha a' cur an cèill: chan e `Copy` e, mar sin bidh e a' gluasad mar dhùr-dhùileach fìor nuair a thèid a sgaoileadh.
struct MockUnboundSock {
  /// Comharra aon-seo a thaghas an àite aig an dhùr-dhùileach faidhle.
  fd_id: usize,
}

/// Seòladh aghaidh a chaidh a dhìleabhadh bho chomharra a' chosaid, gu dearbhachd.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Làimhseachadh smuigheadh air a chumail suas le slighe gun chrìoch.
///
/// Bidh smuigheadh air a chur eadar ath-sgrùdadh an sleibhe is suidheachadh a' fuireach san tasgairt, mar sin
/// chan eil an rèidh-obrachaidh a' cur stad air nòtabas a chaidh a chur an cèill mu thràth.
#[derive(Clone)]
struct ParkWake {
  /// Smuig rèidh-obrachaidh a tha ann an suidheachadh.
  tx: Sender<()>,
}

impl ParkWake {
  /// Cruthaich an taobh a-ghabhail a chumaidh an rèidh-obrachaidh is an làimhseachadh co-fhreagach.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Cruthaich làimhseachadh airson cridh nach dèan suidhean a-riamh.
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

/// Leig saor smuigheamairear tasgairt àlainn a tha a' cur stad air rèidh a bha ann an suidheachadh.
struct ThreadWake {
  /// Rèidh air a chur stad ann an `block_on`.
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

/// Tiomail `fut` air an rèidh-churaidh gus deidheadh.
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

/// Falamhaich gnothach àlainn is tasgairean àlainn airson aon chridh, gus am bi `stop` air a chur an cèill.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Bidh `run_step` a' ruith gnothach a-raon an toiseach, an uair sin fo bhàrbar uile-eileamaid an gheata-sleibhe
    // ath-sgrùd an bhogsa a-steach is an tasgairt àlainn, agus an uair sin suidheachadh ceadaichte.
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

/// Ruit `!Send` future air `SPAWN_CORE` is feàrm airson an toraidh.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // Tha an toradh a-staigh a' aithris toradh fhasaidh an dualchais a chaidh a chur a-steach don chru; eadhon ma tha feum air fhasaidh a-rithist, tha an làmh fhathast dligheach.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // Bidh dà thearmonachd àlainn `Rc<Cell>` a' dèanamh am future seo `!Send`; chan eil an dà cheann ach
      // air an cruthachadh is air an cleachdadh air a' chridd-obrachaidh, gu bràth air an rèidh-churaidh.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // Leig saor an rèidh-obrachaidh a tha ann an suidheachadh, gus am faic a luath-sgrìob an comharra stad.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Sgaoil socaidean a tha a' cur an cèill le taghadh luaineachd dà-thaobhach, is dèan sgrùdadh air fuasgladh an luchdadh.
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

  // Bidh cridh 0 a' gabhail dleastoras an neach-ghabhail: bidh gach socaid air a thaghadh le
  // poileasaidh luaineachd dà-thaobhach, is air a ghluasad tro fhàsg stiùireach a' chridd-sùbhaich.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Bidh gach port a' falamhachadh socaidean air an cur gu a chridd fhèin.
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

  // Ma thèid socaidean a ghabhail a dhìon, bidh gach dìon air a leigeil saor, is an taobh-luchdadh a' tilleadh gu neoni.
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

## Cùis dealbhadh

Tha dà dhòigh chumanta ann airson còmhdhail eadar-chridh: cuaird iomlan a roinn, no sligheon neo-eisimeachail a bhunachadh airson gach pàir de chridden. Feumaidh cuaird roinnte còmhraidh iomlan, is bidh barrachd còmhstri 's a bhith barrachd chridh ann; bidh sligheon neo-eisimeachail a' cur còmhstri fo smachd eadar aon phàir de chridden, ach faodaidh cuimhne slòca `core_cnt²` fàsgan a bhith mòran nas motha na an t-suim chòmhdhail a tha ann gu dearbh. Bidh `hio_mesh` a' gleidheadh nàdar gun chnèag nan sligheon neo-eisimeachail, is a' cur roinn nan slòcaan gu a' chiad sgrìobhadh: chan eil ach `core_cnt²` ceann-fàisg is `core_cnt` geata-smuigheadh ann an cosgais stèidhichte, is cosgais fhìor a' fàs le pàir stèidhichte gnìomhach. Cha bhi pàir chridh sàmhach slòca a roinn no còmhstri sreath-còcachaidh a chruthachadh.

Tha dealbhadh oir-sleibhe air a chur an aghaidh neo-chothromalachd cosgais eadar an dà thaobh. Bidh gineadair a' dèanamh aon `light_barrier` is aon leughadh stàit air gach teachdar; chan eil cridh-sùbhaich `CORE_RUNNING` no `CORE_NOTIFIED` a' cur an gnìomh gairm-chist; bidh cleachdaiche a' dèanamh aon `heavy_barrier` air gach suidheachadh, is ath-sgrùdadh an tasgairt an dèidh dol a-steach don stàt-sleibhe a' cur casg air uinneag smuigheadh a chall. Chan eil ach gineadair a ghabhail bho `CORE_SLEEPING` gu `CORE_PENDING` a' gairm smuigheadh a' chùil-rèidh, is `CORE_NOTIFIED` air a fhoillseachadh is a' chùil-rèidh a' gabhail ris; ma thilleas, tilleas gu `CORE_SLEEPING`, is bidh nòtabas gineadair nas fhaisge a' tòiseachadh smuigheadh a-rithist. Bidh gineadair a' bualadh `CORE_PENDING` sealbhachadh air a dh'iomadh a feàrm gus am bi e air a shuidheachadh, mar sin chan eil oir ann far a bheil «sealbhachadh ach gu bràth lìbhrigthe» air a mheas air a chur an cèill. Bidh geataichean sreath-còcachaidh air an lìonadh neo-eisimeachail a-rèir chridh, is chan eil nòtabas aon ghineadair a' dèanamh stàt-sleibhe cridh aonaichte neònach.

Tha suidheachadh soicsean a' cleachdadh taghadh air thuaiream dà-phàirteach: aig gach turadh, bidh e a' leughadh a-mhàin àireamhan sgaoilte dà theasachan is a' taghadh am fear as aotroma, chan eil e a' feumachdainn luchan farsaing, chan eil e a' feumachdainn snap atomic airson gach teasa. Tha cunntadairean `CoreLoadTable` air leighe aca fhèin, chan eil toradh taghaidh ach moladh suidheachaidh seach puing co-sheòrsa; tha dearbhadh fìor air a dhèanamh le `OwnedConnGuard`, bidh fàire luirg, cur dheth is dùnadh uile a' dèanamh ath-thilgeal mionaideach air aon ghabhail nuair a dh'fhuasglas an cnuas. Tha staid an taghair a' fuireach còmhla ris a' phort aig an teasa fhèin, bidh `PowerOfTwo` is `RoundRobin` aig àm seasmhach, bidh `LeastLoaded` a' scanadh gu loidhneach.
