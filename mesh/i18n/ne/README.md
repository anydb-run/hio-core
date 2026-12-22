# hio_mesh

hio चालु रूपको क्रस-कोर सञ्चार तह, साझा मेमोरी बह्युकोर र थ्रेड-बाइन्ड चालु रूपका लागि। यसले प्रत्येक कोर जोडीको लागि एक दिगार्गित एक-उत्पादक एक-उपभोक्ता च्यानल तय गर्छ, प्रत्येक कोरको लागि बाहिरी उत्पादकहरूले समानान्तर लेखन गर्न सक्ने एक इनबोक्स तय गर्छ, र स्लीप एजद्वारा क्रस-कोर जागा समन्वय गर्छ।

च्यानल र इनबक्सको माथि तीनवटै उपप्रणाली: `SockDispatcher` ले लिसनिङ पक्षबाट प्राप्त भएका अनबाउन्ड सकेटहरूलाई लोडका आधारमा विभिन्न कोरमा वितरण गर्छ; `SpawnHub` ले कोरअनुसार इनबक्स स्थापना गरी तिनलाई worker र client मा विभाजन गर्छ, `SpawnClient::spawn_on` ले `!Send` future लाई निर्दिष्ट कोरमा कार्यान्वयनका लागि पठाउँछ; `Sharded<T>` ले प्रत्येक कोरका लागि समर्पित थ्रेडमा `!Send` सेवा इन्स्टान्सको एक प्रति राख्छ र कोरहरूबीच कल गर्ने प्रवेशबिन्दु प्रदान गर्छ। `Sharded` ले प्रत्येक खण्डभित्रको `SpawnInbox` र जगाउने स्लट `WakeSlot` सिधै प्रयोग गर्छ, `SpawnHub` वा `WakeMatrix` हुँदै जाँदैन। यी सबै पथहरूले स्वामित्व मात्र हस्तान्तरण गर्छन्, टास्कको अवस्था साझा गर्दैनन्।

## केन्द्रिय विशेषताहरू

- लेजी एलाकेसन निर्देशित SPSC म्याट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` ले मात्र `core_cnt²` वटा `CachePad<LazySpscRing<T>>` हेडर एलाकेट गर्छ, स्लट एरे पहिलो लेखनमा मात्र एलाकेट हुन्छ। सञ्चार नभएका निर्देशित जोडीहरू र प्रयोग नभएका डायगोनलले स्लट मेमोरि खान्दैनन्। `CachePad` x86_64 र aarch64 मा 128 बाइट एलाइनमेन्ट राख्छ, आसपासका निर्देशित जोडीहरूले एकअर्कासँग क्याश लाइनको लागि संघर्ष गर्दैनन्। म्याट्रिक्स `!Sync` छ, `split` ले कोर अनुसार एउटै `CoreEndpoint` काट्छ; एण्डपాయిन्ट `Send` तर `!Sync` छ, जसले प्रत्येक रिङमा एउटा मात्र प्रोड्युसर थ्रेड र एउटा मात्र कन्स्युमर थ्रेड हुनेमा न्यून गर्छ।
- खण्डित, बिना-बाकस MPSC इनबक्स: `MpscInbox<T>` ले मानहरू सिधै `hio_queue::MpscSeg<T>` मा सञ्चय गर्छ; पहिलोपटक कतारमा थपिनुअघि कुनै आवंटन गर्दैन, स्थिर ट्राफिकमा 64-स्लटका ब्लकहरू पुनःप्रयोग गरी दुईवटा अतिरिक्त ब्लक सुरक्षित राख्छ, जसले प्रत्येक सन्देशलाई छुट्टै बाकसमा प्याक गर्नुपर्ने आवश्यकता हटाउँछ। कतारमा थप्दा पहिले `pending_cnt.fetch_add(1, Release)` गरी मान लेखिन्छ, त्यसैले निद्राको सीमामा गरिने पुनःजाँचले प्रकाशित भइरहेका तत्त्वहरू छुटाउँदैन; `try_pop` ले तत्त्व निकालेपछि `fetch_sub(1, Release)` गर्छ, र स्थान कब्जा भएर पनि प्रकाशित नभएको तत्त्व भेटिएमा खाली चक्रमा बस्नुको सट्टा पछि हट्छ, `trim_spare` ले अतिरिक्त ब्लकहरू फिर्ता गर्न सक्छ। प्रोड्युसर ह्यान्डल `MpscPush<'_, T>` र `InboxTx<T>` ले `Sync` लागू गरेर धेरै प्रोड्युसरले साझा रूपमा लेख्न सक्षम बनाउँछन्; `InboxRx<T>` र `MpscInbox` ले एक-बाइटको लक-रहित जगाउने स्लट `InboxWaker` मार्फत शून्य-पोलिङ `recv_async` र `drain_async` प्रदान गर्छन्।
- स्लीप एज जागा: `CoreWakeGate<R>` ले `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` चार अवस्थाले दुवै पक्ष समन्वय गर्छ, अवस्था यन्त्रले `hio_queue::SleepGate` पुनःप्रयोग गर्छ, एक्सइक्युटर र अन्य hio घटकहरूसँग एउटै Dekker एज बन्द गर्छ। उत्पादकले पहिले सन्देश प्रकाशित गर्छ, `light_barrier` चलाएपछि अवस्था पढ्छ; केवल `CORE_SLEEPING -> CORE_PENDING` यो संकुचित एजले `RemoteWake` को कल गरेर कर्नलमा प्रवेश गर्छ, पछिनौतले स्वीकार गरेपछि `CORE_NOTIFIED` राख्छ। `CORE_PENDING` मा ठोक्किएका उत्पादकहरूले यो स्वीकार पक्का भएसम्म पर्खिन्छन्, पुग्न नसकेको स्वीकारलाई सूचित भइसकेको मान्दैनन्; जागा असफल भए एज `CORE_SLEEPING` मा फिर्ता गर्छ, अर्को उत्पादक (वा कल्याँतकर्ता पुनःप्रयास) ले जागा पुनः सुरु गर्छ। उपभोक्ता `prepare_sleep` ले पहिले स्लीप अवस्थामा प्रवेश गर्छ (यो क्रियाले आफैमा पूर्ण प्रक्रिया लेखन बफर रीफ्रेस दिन्छ), पछि कतै पुनःजाँच गर्छ, वास्तवमै कार्य नभएकोमा मात्र झुनिएको दिन मिल्छ; झुनिएको फर्किएपछि `finish_sleep` चलाउँछ। `WakeMatrix<R>` ले प्रत्येक कोरको लागि एक स्वतन्त्र केस-लाइन एलाइनेड गेट राख्छ, `new` ले स्वतन्त्र अवस्था बनाउन सकिन्छ, `new_with_state` ले एक्सइक्युटरको `CoreState` साझा गर्न सकिन्छ।
- दूरस्थ रूपमा `!Send` future कार्यान्वयन: `SpawnClient::spawn_on` का सीमाहरू `F: AsyncFnOnce() -> T + Send + 'static` र `T: Send + 'static` हुन्; क्लोजरको परिवेश र आउटपुट थ्रेडहरूबीच पार गर्न सक्नुपर्छ, तर लक्ष्य कोरभित्र निर्मित future `!Send` हुन सक्छ र यसले `Rc`, `Cell`, `RefCell` समावेश गर्न सक्छ। लक्ष्य कोरको थ्रेड `CoreContext` मा प्रवेश गरेपछि क्लोजर कार्यान्वयन गरी `try_spawn_local` मार्फत future लाई शेड्युल गरिन्छ; panic लाई समातेर `MeshError::TaskPanicked` मा रूपान्तरण गरिन्छ। परिणाम `RemoteJoinHandle<T>` मार्फत फर्काइन्छ। यो ह्यान्डल `hio_queue::Oneshot` को लक-रहित एक-मान च्यानलमा आधारित छ; लक्ष्य कोरले परिणाम प्रकाशित गर्दा लक लगाउँदैन, त्यसैले मूल कोर, तेस्रो कोर वा बाह्य एक्जिक्युटरबाट पनि प्रतीक्षा गर्न सकिन्छ; ह्यान्डल फ्याँक्दा प्रतीक्षा मात्र हटाइन्छ, टास्क रद्द हुँदैन। टास्क पहिले कतारमा थपिएपछि मात्र जगाइन्छ, त्यसैले `spawn_on` ले `(RemoteJoinHandle<T>, Result<()>)` फर्काउँछ: बाहिरी भागले टास्क अझै कतारमा नथपिएको जनाउँछ, भित्री भागले कतारमा थपिएको टास्कको जगाउने परिणाम जनाउँछ। जगाउन असफल भएमा `MeshError::WakeFailed` फर्काइन्छ; टास्क अझै इनबक्समै रहन्छ र ह्यान्डल मान्य रहन्छ। कलरले `SpawnClient::notify` प्रयोग गरी जगाउने प्रयास दोहोर्‍याएपछि सामान्य रूपमा ह्यान्डललाई await गरेर परिणाम प्राप्त गर्न सक्छ; पुनःपठाउनुपर्दैन र परिणाम पनि हराउँदैन।
- सममित खण्डित कन्टेनर: `Sharded<T>` ले प्रत्येक कोरका लागि समर्पित थ्रेडमा `!Send` सेवा इन्स्टान्सको एक प्रति निर्माण गर्छ; `invoke_on` / `invoke_on_all` / `map_reduce` ले कोरहरूबीच कल गरी परिणामहरू एकत्रित गर्छन्, र `stop` ले पहिले टास्कहरू खाली गरी पछि एउटामाएक गरी संसाधन फिर्ता गर्छ। `invoke_on` ले जगाउने सङ्केत केवल एकपटक पठाउँछ: टास्कले सो खण्डको `SpawnInbox` मा लेखेपछि, खण्डको आफ्नै मूल जगाउने तत्त्वले लक्ष्य Future लाई एकैसाथ चिह्नित गरी लूपलाई जगाउँछ; खण्डको लूप र स्टप सङ्केतले एउटै आन्तरिक लक-रहित जगाउने स्लट `WakeSlot` साझा गर्छन्। पुरानो जगाउने तत्त्व प्रतिस्थापन गर्दा त्यसलाई केवल अवकाश लिस्टमा जोडिन्छ र स्लट डिस्ट्रक्ट हुँदा मात्र संसाधन रिहा गरिन्छ। सुरुआती प्रवेशबिन्दु तीन तहका छन्: `start_with` ले एकल प्यारामिटरसहित सुरु गर्छ, `start_with_arg` ले प्रत्येक कोरका लागि प्यारामिटर लिन्छ, र `start_with_enter` ले ड्राइभर स्थापना भएपछि कार्य-थ्रेडसँगै निस्कनेसम्म रहने एन्ट्री गार्ड स्थापना गर्छ, जसले `init` र सबै कलहरूलाई ओभरराइड गर्छ; `start_with_enter_tick` ले खण्डित एक्जिक्युटरलाई कलरको रनटाइममा प्रयोग भएको टाइमर स्केल नै पालना गर्न दिन्छ। `core_cnt`, `stop` र `stop_blocking` ले क्रमशः खण्डहरूको सङ्ख्या जाँच्ने, एसिङ्क्रोनस वा सिङ्क्रोनस रूपमा बन्द गर्ने कार्य गर्छन्।
- सकेट वितरण: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ले कोरको सङ्ख्या, रिङको क्षमता, जगाउने म्याट्रिक्स र छनोट नीति निश्चित गर्छ; `split` ले प्रत्येक कोरलाई एउटा `SockCorePort`, साझा `Arc<CoreLoadTable>` र `Arc<WakeMatrix<R>>` दिन्छ। `CoreLoadTable` मा प्रत्येक कोरका लागि क्यास लाइनसँग अलाइन गरिएको एउटा `AtomicU32` हुन्छ; `SelectPolicy::PowerOfTwo` ले केवल दुईवटा रिल्याक्स्ड रिड गरी स्थिर समयमा लक्ष्य छनोट गर्छ, `RoundRobin` ले पोर्ट-विशिष्ट कर्सर प्रयोग गर्छ, र `LeastLoaded` ले रैखिक स्क्यान गर्छ; यादृच्छिक स्रोत `fastrand::Rng` हो र यसको सिड कलरले दिन्छ। प्रत्येक वितरणमा पहिले `OwnedConnGuard::acquire` ले लक्ष्यको लोड स्लट कब्जा गर्छ; रिङ भरिएमा, क्यान्सिल भएमा वा बन्द भएमा एनभलप डिस्ट्रक्ट हुँदा स्वतः रोलब्याक हुन्छ। लक्ष्य कोरले `try_recv_from` वा `drain_inbox` मार्फत `AdoptedSock<S>` प्राप्त गर्छ; सकेट जीवित रहुन्जेल लोड गणना कायम रहन्छ, र गार्ड रिहा भएपछि सो कोरको गणना एकले घट्छ—अरू कुनै कनेक्सन नभएमा शून्य हुन्छ। `dispatch_to` ले सिधै निर्दिष्ट कोरमा पठाउँछ, र `try_recv_envelope_from` ले गार्डसहितको `SockEnvelope<S>` फिर्ता गर्छ; `new_from_remote_li` ले प्रत्येक कोरको जगाउने ह्यान्डल प्रयोग गरी सिधै डिस्प्याचर निर्माण गर्छ, र `load_table` / `wake_gate` / `has_pending` ले कार्य-थ्रेडहरूलाई जानकारी जाँच्न दिन्छ।

## फाइल ब्यवस्था

- `src/lib.rs`: मोड्युल घोषणा, crate रूट रि-एक्सपोर्ट, crate-स्तर कागजात र ग्लोबल लिन्ट साझा।
- `src/error.rs`: `MeshError` का विफलता शाखाहरू र `Result<T>` एलियस।
- `src/spsc.rs`: `MeshSpscMatrix` र कोर-अनुसार एण्डपాయిन्ट `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` र प्रोड्युसर ह्यान्डल `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` चार-अवस्था एज र `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` र `hio_queue::Oneshot` मा आधारित `RemoteJoinHandle`।
- `src/sharded/`: `Sharded<T>` सममित खण्डित कन्टेनर हो, जसमा प्रत्येक खण्डको इनबक्स, जगाउने स्लट, सुरुआती ह्यान्डशेक, स्टप सङ्केत र कार्य-थ्रेडको जीवनचक्र समावेश छ; कार्य-थ्रेडको स्ट्याकको तल्लो सीमा रनटाइमको सीमासँग मेल खान्छ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` र `SelectPolicy`।
- `examples/spawn_dispatch.rs`: रिमोट `!Send` future चलाउन र कोर-अनुसार सकेट डिस्प्याच गर्ने पूर्ण प्रदर्शन।

## प्रयोग र इन्टरफेस

तलको पूर्ण चलनसमर्थन उदाहरण `examples/spawn_dispatch.rs` संग सम्बन्धित छ:

```rust
//! कार्य कोरमा `!Send` future चलाउनुहोस्, र mesh को प्रत्येक कोरमा सकेट वितरण गर्नुहोस्।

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

/// रिमोटबाट उत्पन्न कार्य कोर प्राप्त गर्नुहोस्।
const SPAWN_CORE: usize = 0;

/// वितरकमा दिइएका सकेट संख्या।
const CONN_CNT: usize = 16;

/// वितरकले समेटेको कोर संख्या।
const CORE_CNT: usize = 3;

/// रिंग क्षमता: प्रत्येक वितरण गरिएको सकेट समावेश हुन्छ, कतै भरिएर फिर्ता हुँदैन।
const RING_CAP: usize = CONN_CNT;

/// प्रत्येक गोलामा कार्य थ्रेडले संसाधित कार्य र कार्य बजेट।
const BUDGET: usize = 32;

/// रैखिक सकेट सिमुलेशन: `Copy` होइन, त्यसैले वितरण गर्दा वास्तविक वर्णनकर्ताजस्तै सार्छ।
struct MockUnboundSock {
  /// फाइल वर्णनकर्ताको ठाउँमा एकात्मक पहिचान।
  fd_id: usize,
}

/// सकेट पहिचानबाट व्युत्पन्न निश्चित प्रतिपक्ष पत्ता।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// अवबद्ध च्यानलले समर्थन गर्ने जागा ह्यान्डल।
///
/// स्लीप पुनःजाँच र झुनिएको बीचमा पठाइएको जागा कतैमा रहन्छ, त्यसैले
/// कार्य थ्रेडले पहिल्यै भइसकेको सूचनामा अड्कदैन।
#[derive(Clone)]
struct ParkWake {
  /// झुनिएको कार्य थ्रेड जागा गर्नुहोस्।
  tx: Sender<()>,
}

impl ParkWake {
  /// कार्य थ्रेडले राख्ने रिसिभिङ पक्ष र सम्बन्धित ह्यान्डल बनाउनुहोस्।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// कहिल्यै झुनिएन कोरको लागि ह्यान्डल बनाउनुहोस्।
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

/// पर्खाइ थ्रेड झुनिएको हटाउने स्थानीय कार्य जागाकर्ता।
struct ThreadWake {
  /// `block_on` मा अडकेको थ्रेड।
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

/// कल्याँतकर्ता थ्रेडमा `fut` समाधान सम्म चलाउनुहोस्।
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

/// एकल कोरका लागि उत्पन्न कार्य र स्थानीय कार्य खाली गर्नुहोस्, `stop` सेट हुनसम्म।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ले पहिले कतै रहेका कार्य चलाउँछ, पछि स्लीप गेटको पूर्ण ब्यारियर तहामा
    // इनबोक्स र स्थानीय कतै पुनःजाँच गरेपछि मात्र झुनिएको दिन मिल्छ।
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

/// `SPAWN_CORE` मा `!Send` future चलाएर नतिजा पर्खनुहोस्।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // भित्री भागको परिणामले कतारमा थपिएको टास्कको जगाउने परिणाम जनाउँछ; जगाउने प्रयास दोहो
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // दुई `Rc<Cell>` स्थानीय चरले यो future `!Send` बनाउँछ; दुवै नै
      // कार्य कोरमा मात्र सिर्जना र प्रयोग हुन्छन्, कल्याँतकर्ता थ्रेडमा होइन।
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // झुनिएको कार्य थ्रेड प्रकाशित गर्नुहोस्, उसको लुपले रोक्न चिन्ह देखोस्।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// द्वितीय यादृच्छिक छनोटले सिमुलेटेड सकेट वितरण गरी लोड प्रकाशन जाँच गर्नुहोस्।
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

  // कोर 0 स्वीकारकर्ताको रूपमा: प्रत्येक सकेट द्वितीय यादृच्छिक
  // नीतिले छनोट गरिन्छ, र लक्ष्य कोरको दिगार्गित रिंगमा सार्छ।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // प्रत्येक पोर्टले आफ्नै कोरतिर पठाइएका सकेट खाली गर्छ।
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

  // स्वीकारिएका सकेट फाल्दा सबै गार्ड प्रकाशित हुन्छ, र लोड तालिका शून्य हुन्छ.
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

## डिजाइन पृष्ठभूमि

क्रस-कोर सञ्चारमा दुईवटा सामान्य विधि हुन्छन्: एक वैश्विक कतै साझा गर्ने, वा प्रत्येक कोर जोडीको लागि स्वतन्त्र च्यानल बनाउने। साझा कतैले वैश्विक समन्वय आवश्यक हुन्छ, कोर जति बढी हुन्छ त्यति नै प्रतियोगिता बढ्छ; स्वतन्त्र च्यानलले प्रतियोगिता एक जोडी कोरसम्म सीमित गर्छ, तर `core_cnt²` रिंगहरूको स्लट मेमोरी वास्तविक सञ्चार मात्राभन्दा धेरै बढी हुन सक्छ। `hio_mesh` ले स्वतन्त्र च्यानलको लक-मुक्त गुण कायम राख्छ, साथै स्लट वितरण पहिलो लेखनसम्म साक्षर्य गर्छ: स्थिर खर्च केवल `core_cnt²` रिंग सिरा र `core_cnt` जागा गेट, वास्तविक खर्च सक्रिय निर्देशित जोडीसँग बढ्छ। सुस्त कोर जोडीले न स्लट वितरण गर्छ, न केस-लाइन प्रतियोगिता सृजना गर्छ।

स्लीप एजको डिजाइन दुवै पक्षको खर्च असममितताका लागि छ। उत्पादकले प्रत्येक सन्देशमा केवल एकपटक `light_barrier` र एकपटक अवस्था पठन चलाउँछ, `CORE_RUNNING` वा `CORE_NOTIFIED` लक्ष्यले सिस्टम कल प्रेरित गर्दैन; उपभोक्ताले प्रत्येक झुनिएपछि केवल एकपटक `heavy_barrier` चलाउँछ, र स्लीप अवस्थामा प्रवेश गरेपछिको कतै पुनःजाँचले गुमाइएको जागा झोका बन्द गर्छ। केवल `CORE_SLEEPING` बाट `CORE_PENDING` मा स्वीकार गर्ने उत्पादकले पछिनौत जागा कल गर्छ, पछिनौतले स्वीकार गरेपछि `CORE_NOTIFIED` प्रकाशित गर्छ; असफल भए `CORE_SLEEPING` मा फिर्ता, पछाडि उत्पादकको सूनाले यो जागा पुनः सुरु गर्छ। `CORE_PENDING` मा आँधी-टुफानमा रहेको स्वीकारमा ठोक्किएका उत्पादकहरूले पक्का भएसम्म पर्खिन्छन्, त्यसैले "स्वीकार गरियो तर कहिल्यै पुगेन" लाई सूचित भइसकेको मानिने एज हुँदैन। गेटले कोर अनुसार स्वतन्त्र रूपमा केस-लाइन भर्छ, एक उत्पादकको सूनाले छिमेकी कोरको स्लीप अवस्था नुर्ख्दैन।

सकेट प्लेसमेन्ट दोस्रो-अंक योग्य छनोट प्रयोग गर्छ: प्रत्येक पटक दुईवटा कोरका रिलैक्स्ड गन्तक पढेर हल्का छनोट गर्छ, ग्लोबल लक चाहिँदैन, नै सबै कोरहरूको एटमिक स्न्यापशट चाहिँदैन। `CoreLoadTable` का गन्तकहरू स्वतन्त्र हुन्, छनोट नतिजा मात्र प्लेसमेन्ट संकेत हो, सिंक बिन्दु होइन; वास्तविक सहीपन `OwnedConnGuard` ले न्यून गर्छ, रिङ पुरा, रद्द र बन्द एनभेलप डिस्ट्रक्सनमा छरछिँट रूपमा एउटा मात्र लिने रोलबैक गर्छ। सेलेक्टर अवस्था पोर्टसँगै आइसको कोरमा रहन्छ, `PowerOfTwo` र `RoundRobin` स्थिर समयमा, `LeastLoaded` रेखीय स्क्यानमा।
