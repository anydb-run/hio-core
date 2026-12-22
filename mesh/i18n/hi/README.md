# hio_mesh

hio रनटाइम का क्रॉस-कोर संचार स्तर, साझा-मेमोरी मल्टी-कोर और थ्रेड-बाइंड रनटाइम के लिए। यह प्रत्येक कोर जोड़ी के लिए एक दिगम इकाई-उत्पादक-इकाई-उपभोक्ता चैनल बनाए रखता है, प्रत्येक कोर के लिए एक ऐसे इनबॉक्स को बनाए रखता है जिसमें बाहरी उत्पादक समानांतर लेखन कर सकते हैं, और स्लीप-एज के द्वारा क्रॉस-कोर विजार्ड का समन्वय करता है।

चैनल और इनबॉक्स के ऊपर तीन सबसिस्टम प्रदान किए जाते हैं: `SockDispatcher` लिसनिंग साइड से प्राप्त अनबाइंडेड सॉकेट्स को लोड के अनुसार विभिन्न कोरों में वितरित करता है; `SpawnHub` कोर के अनुसार इनबॉक्स स्थापित करता है और उन्हें worker तथा client में विभाजित करता है, `SpawnClient::spawn_on` `!Send` future को निर्दिष्ट कोर पर निष्पादन हेतु भेजता है; `Sharded<T>` प्रत्येक कोर के लिए समर्पित थ्रेड पर एक `!Send` सेवा इंस्टेंस रखता है और क्रॉस-कोर कॉल का प्रवेश बिंदु प्रदान करता है। `Sharded` सीधे प्रत्येक शार्ड के भीतर के `SpawnInbox` और वेक स्लॉट `WakeSlot` का उपयोग करता है, `SpawnHub` या `WakeMatrix` के माध्यम से नहीं। ये सभी पथ केवल स्वामित्व प्रेषित करते हैं, टास्क स्टेट साझा नहीं करते।

## मुख्य विशेषताएँ

- तनिक (लेज़ी) आवंटन वाला डायरेक्टेड SPSC मैट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` केवल `core_cnt²` `CachePad<LazySpscRing<T>>` हेडर आवंटित करता है, स्लॉट एरे का आवंटन प्रथम लेखन पर ही होता है। अ-संचारित निर्देशित जोड़ी और अ-उपयोगी विकर्ण स्लॉट मेमोरी नहीं घोंघाते। `CachePad` x86_64 तथा aarch64 पर 128 बाइट एलाइनमेंट के अनुसार व्यवस्थित रहता है, पड़ोसी निर्देशित जोड़ी एक-दूसरी की कैश लाइन की प्रतियोगिता नहीं करती। मैट्रिक्स `!Sync` है; `split` प्रत्येक कोर के लिए एक अद्वितीय `CoreEndpoint` अलग करता है; एंडपॉइंट `Send` परंतु `!Sync` है, जिससे हर रिंग में केवल एक प्रोड्यूसर थ्रेड और एक कंज़्यूमर थ्रेड रहने की गारंटी होती है।
- सेगमेंटेड बिना-बॉक्स MPSC इनबॉक्स: `MpscInbox<T>` सीधे `hio_queue::MpscSeg<T>` में मान संग्रहीत करता है, पहली बार कतार में जोड़ने से पूर्व कोई आवंटन नहीं करता, स्थिर ट्रैफ़िक में 64-स्लॉट ब्लॉकों का पुन: उपयोग करता है और दो अतिरिक्त ब्लॉक आरक्षित रखता है, प्रत्येक संदेश हेतु अब बॉक्सिंग नहीं करता। कतार में जोड़ने पर पहले `pending_cnt.fetch_add(1, Release)` होता है फिर मान लिखा जाता है, स्लीप एज पर पुन: जाँच से प्रकाशित हो रहे तत्वों का कोई नुकसान नहीं होता; `try_pop` द्वारा निकालने के बाद `fetch_sub(1, Release)` होता है, आरक्षित परंतु अप्रकाशित तत्वों का सामना होने पर खाली चक्र करने के बजाय पीछे हटता है, `trim_spare` अतिरिक्त ब्लॉक वापस कर सकता है। प्रोड्यूसर हैंडल `MpscPush<'_, T>` और `InboxTx<T>` `Sync` को लागू करते हैं ताकि बहु-प्रोड्यूसर साझा लेखन संभव हो, `InboxRx<T>` और `MpscInbox` एक-बाइट लॉक-फ़्री वेक स्लॉट `InboxWaker` के माध्यम से ज़ीरो-पोलिंग `recv_async` और `drain_async` प्रदान करते हैं।
- स्लीप-एज विजार्ड: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` चार अवस्थाओं द्वारा दोनों पक्षों का समन्वय करता है, स्थिति-पुंजी `hio_queue::SleepGate` का पुनर्भोग करती है, एग्जिक्यूटर और अन्य hio घटकों के साथ एक ही डेकर एज पर बंद हो जाती है। उत्पादक पहले संदेश प्रकाशित करता है, `light_barrier` चलाए बाद अवस्था पढ़ता है; केवल `CORE_SLEEPING -> CORE_PENDING` यह संकीर्ण एज ही `RemoteWake` को कर्नेल में प्रविष्टि हेतु कॉल करता है, बैकएंड स्वीकार करने के बाद ही `CORE_NOTIFIED` सेट होता है। `CORE_PENDING` पर टकराने वाला उत्पादक इस क्लेम की पुष्टि तक प्रतीक्षा करता है, अपहुर्त क्लेम को संचारित मानकर नहीं लेता; विजार्ड विफल होने पर एज को `CORE_SLEEPING` में वापस किया जाता है, अगला उत्पादक (या कॉलर रिट्राई) विजार्ड फिर से प्रारंभ करेगा। उपभोक्ता `prepare_sleep` पहले स्लीप-अवस्था में प्रविष्ट होता है (यह संक्रिया स्वयं सम्पूर्ण-प्रक्रिया राइट-बफ़र फ़्लैश करती है), फिर क्यु री-चेक करता है, वास्तव में कोई कार्य न हो तो ही सस्पेंड की अनुमति देता है; सस्पेंड से लौटने पर `finish_sleep` कॉल करता है। `WakeMatrix<R>` प्रत्येक कोर के लिए एक स्वतंत्र कैश-लाइन-एलाइन्ड गेट संरक्षित रखता है, `new` से स्वतंत्र रूप से अवस्था बनानी संभव है, या `new_with_state` से एग्जिक्यूटर का `CoreState` साझा किया जा सकता है।
- रिमोट निष्पादन `!Send` future: `SpawnClient::spawn_on` की बाधाएँ `F: AsyncFnOnce() -> T + Send + 'static` और `T: Send + 'static` हैं, क्लोज़र का संदर्भ और आउटपुट को थ्रेड्स के पार ले जाने की आवश्यकता होती है, लक्ष्य कोर के भीतर क्लोज़र द्वारा निर्मित future `!Send` हो सकता है, जिसमें `Rc`, `Cell`, `RefCell` हो सकते हैं। लक्ष्य कोर थ्रेड के `CoreContext` में प्रवेश करने के पश्चात् क्लोज़र निष्पादित करता है और `try_spawn_local` से future शेड्यूल करता है; panic को पकड़कर `MeshError::TaskPanicked` में परिवर्तित कर लिया जाता है। परिणाम `RemoteJoinHandle<T>` के माध्यम से वापस किया जाता है, यह हैंडल `hio_queue::Oneshot` लॉक-फ़्री सिंगल-वैल्यू चैनल पर आधारित है, लक्ष्य कोर परिणाम प्रकाशित करते समय लॉक नहीं लगाता, इसे मूल कोर, तृतीय कोर या बाहरी एक्ज़ीक्यूटर में प्रतीक्षा किया जा सकता है; हैंडल छोड़ने से केवल प्रतीक्षा समाप्त होती है, टास्क रद्द नहीं होता। टास्क पहले कतार में जाता है फिर जगाया जाता है, अतः `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` लौटाता है: बाहरी भाग केवल यह दर्शाता है कि टास्क अभी कतार में नहीं आया, आंतरिक भाग कतार में आ चुके टास्क के जगाने के परिणाम की रिपोर्ट करता है। जगाने में विफलता होने पर `MeshError::WakeFailed` लौटाया जाता है, टास्क अभी भी इनबॉक्स में रहता है, हैंडल मान्य रहता है, कॉल करने वाला `SpawnClient::notify` से जगाने का पुन: प्रयास करके सामान्यतः हैंडल को await कर परिणाम प्राप्त कर सकता है, पुन: सबमिट करने की आवश्यकता नहीं, परिणाम भी नहीं खोता।
- सममित शार्डेड कंटेनर: `Sharded<T>` प्रत्येक कोर हेतु समर्पित थ्रेड पर एक `!Send` सेवा इंस्टेंस बनाता है, `invoke_on` / `invoke_on_all` / `map_reduce` क्रॉस-कोर कॉल करते हैं और परिणामों को एकत्र करते हैं, `stop` पहले टास्क खाली करता है फिर एक-एक करके रिकवर करता है। `invoke_on` केवल एक बार वेक संकेत भेजता है: टास्क उस शार्ड के `SpawnInbox` में लिखने के पश्चात्, शार्ड का अपना रूट वेकर लक्ष्य Future को एक ही समय पर मार्क कर लूप को जगाता है; शार्ड लूप और स्टॉप सिग्नल एक ही आंतरिक लॉक-फ़्री वेक स्लॉट `WakeSlot` साझा करते हैं, पुराने वेकर को बदलते समय केवल पुराने बॉक्स को रिटायरमेंट लिंक्ड लिस्ट में लटकाया जाता है, स्लॉट के डिस्ट्रक्टर होने पर ही उसे मुक्त किया जाता है। स्टार्टअप प्रवेश तीन स्तरों में होता है: `start_with` यूनिट पैरामीटर से प्रारंभ करता है, `start_with_arg` प्रत्येक कोर का पैरामीटर स्वीकार करता है, `start_with_enter` ड्राइवर स्थापित होने के पश्चात् एक एंट्री गार्ड स्थापित करता है जो वर्क थ्रेड के साथ एग्ज़िट तक जीवित रहता है, `init` और सभी कॉल्स को कवर करता है; `start_with_enter_tick` शार्डेड एक्ज़ीक्यूटर को कॉल करने वाले के रनटाइम टाइमर टिक का उपयोग जारी रखने देता है। `core_cnt`, `stop` और `stop_blocking` क्रमशः शार्ड संख्या और एसिंक्रोनस या सिंक्रोनस बंद होने की क्वेरी करते हैं।
- सॉकेट वितरण: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` कोर संख्या, रिंग क्षमता, वेक मैट्रिक्स और चयन नीति को स्थिर करता है, `split` प्रत्येक कोर को एक `SockCorePort`, साझा `Arc<CoreLoadTable>` और `Arc<WakeMatrix<R>>` प्रदान करता है। `CoreLoadTable` प्रत्येक कोर हेतु एक कैश-लाइन अलाइन्ड `AtomicU32` है; `SelectPolicy::PowerOfTwo` केवल दो रिलैक्स्ड रीड करता है और स्थिर समय में लक्ष्य का चयन करता है, `RoundRobin` पोर्ट-निजी कर्सर का उपयोग करता है, `LeastLoaded` रैखिक स्कैन करता है; रैंडम स्रोत `fastrand::Rng` है, सीड कॉल करने वाले द्वारा दिया जाता है। प्रत्येक वितरण में पहले `OwnedConnGuard::acquire` से लक्ष्य लोड स्लॉट अधिग्रहित किया जाता है, रिंग भरने, रद्द करने या बंद होने पर एनवेलप के डिस्ट्रक्शन के साथ स्वतः रोलबैक हो जाता है। लक्ष्य कोर `try_recv_from` या `drain_inbox` के माध्यम से `AdoptedSock<S>` प्राप्त करता है, सॉकेट के जीवनकाल हेतु लोड गिनती बनाए रखी जाती है, गार्ड रिलीज़ के पश्चात् उस कोर की गिनती एक घट जाती है, अन्य कनेक्शन न होने पर शून्य हो जाती है। `dispatch_to` सीधे निर्दिष्ट कोर पर डिलीवर करता है, `try_recv_envelope_from` गार्ड सहित `SockEnvelope<S>` वापस लेता है; `new_from_remote_li` प्रत्येक कोर के वेक हैंडल से सीधे डिस्पैचर बनाता है, `load_table` / `wake_gate` / `has_pending` वर्क थ्रेड्स की क्वेरी हेतु उपलब्ध हैं।

## फ़ाइल-व्यवस्था

- `src/lib.rs`: मॉड्यूल घोषणाएँ, crate-रूट रि-एक्सपोर्ट, crate-स्तरीय दस्तावेज़ीकरण और वैश्विक लिनट प्रतिबंध।
- `src/error.rs`: `MeshError` के विभिन्न विफलता ब्रांच तथा `Result<T>` एलियास।
- `src/spsc.rs`: `MeshSpscMatrix` तथा प्रत्येक कोर का एंडपॉइंट `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` तथा प्रोड्यूसर हैंडल `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` चतुर्-अवस्था एज तथा `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` तथा `hio_queue::Oneshot`-आधारित `RemoteJoinHandle`।
- `src/sharded/`: `Sharded<T>` सममित शार्डेड कंटेनर, जिसमें प्रत्येक शार्ड का इनबॉक्स, वेक स्लॉट, स्टार्टअप हैंडशेक, स्टॉप सिग्नल और वर्क थ्रेड जीवनचक्र शामिल है; वर्क थ्रेड स्टैक की निचली सीमा रनटाइम से संरेखित है।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` तथा `SelectPolicy`।
- `examples/spawn_dispatch.rs`: रिमोट निष्पादन `!Send` फ्यूचर तथा कोर-वार सॉकेट डिस्पैचिंग का पूर्ण प्रदर्शन।

## उपयोग और इंटरफ़ेस

निम्नलिखित पूर्ण चालू-उदाहरण `examples/spawn_dispatch.rs` के संगत है:

```rust
//! कार्य कोर पर `!Send` फ्यूचर चलाए, और मेश के विभिन्न कोरों के बीच सॉकेट डिसपैच करें।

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

/// रिमोट-निर्मित कार्य-कोर स्वीकार करें।
const SPAWN_CORE: usize = 0;

/// डिस्पैचर को सौंपे जाने वाले सॉकेटों की संख्या।
const CONN_CNT: usize = 16;

/// डिस्पैचर द्वारा कवर किए गए कोरों की संख्या।
const CORE_CNT: usize = 3;

/// रिंग क्षमता: प्रत्येक डिसपैच किए गए सॉकेट को समायोजित किया जा सके, क्यु-फुल रोलबैक न हो।
const RING_CAP: usize = CONN_CNT;

/// प्रत्येक राउंड में वर्क-थ्रेड द्वारा संसाधित जॉब और टास्क बजट।
const BUDGET: usize = 32;

/// रैखिक सॉकेट का सिमुलेशन: `Copy` नहीं, इसलिए डिसपैच समय पर वास्तविक डिस्क्रिप्टर की भाँति मूविड होता है।
struct MockUnboundSock {
  /// फ़ाइल-डिस्क्रिप्टर के स्थान पर एकल अभिज्ञापक।
  fd_id: usize,
}

/// सॉकेट-अभिज्ञापक से व्युत्पन्न निर्धारित कॉन्टर्नरी पता।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// बेबाउंड चैनल द्वारा समर्थित विजार्ड हैंडल।
///
/// स्लीप-रीचेक और सस्पेंड के बीच भेजा गया विजार्ड क्यु में रह जाता है, अतः
/// वर्क-थ्रेड पहले से घटी नोटिफ़िकेशन पर ब्लॉक नहीं होता।
#[derive(Clone)]
struct ParkWake {
  /// सस्पेंडेड वर्क-थ्रेड को विजार्ड करें।
  tx: Sender<()>,
}

impl ParkWake {
  /// वर्क-थ्रेड द्वारा धारित रिसीवर और संगत हैंडल बनाएँ।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// कभी न सस्पेंड होने वाले कोर के लिए हैंडल बनाएँ।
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

/// प्रतीक्षा-थ्रेड सस्पेंड के स्थानीय टास्क विजार्डर को हटाएँ।
struct ThreadWake {
  /// `block_on` में ब्लॉकेड थ्रेड।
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

/// कॉलिंग थ्रेड पर `fut` को पूर्णता तक ड्राइव करें।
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

/// एकल कोर के लिए निरंतर सैनिएटेड जॉब और स्थानीय टास्क खाली करें, जब तक `stop` सेट न हो।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` पहले क्युएड जॉब चलाता है, फिर स्लीप-गेट के फुल-बारियर के तहत
    // इनबॉक्स और स्थानीय क्यु को पुनःजाँच करता है, तब ही सस्पेंड की अनुमति देता है।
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

/// `SPAWN_CORE` पर `!Send` फ्यूचर चलाए और परिणाम की प्रतीक्षा करें।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // आंतरिक भाग का परिणाम कतार में आ चुके टास्क के जगाने के परिणाम की रिपोर्ट करता है; भले ही जगाने का पुन: प्रयास आवश्यक हो, हैंडल फिर भी मान्य रहता है।
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // दो `Rc<Cell>` लोकल वेरिएबल इस फ्यूचर को `!Send` बनाते हैं; दोनों केवल
      // कार्य-कोर पर निर्मित और उपयोग किए जाते हैं, कभी कॉलिंग थ्रेड पर नहीं।
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // सस्पेंडेड वर्क-थ्रेड को मुक्त करें, ताकि उसका लूप स्टॉप-फ़्लैग देख सके।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// द्वि-रैंडम चयन से सिमुलेटेड सॉकेट डिसपैच करें, और लोड-रिलीज़ की जाँच करें।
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

  // कोर 0 एक्सीप्टर के रूप में कार्य करता है: प्रत्येक सॉकेट द्वि-रैंडम
  // नीति से चुना जाता है, और लक्षित कोर के दिगम रिंग के माध्यम से स्थानांतरित होता है।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // प्रत्येक पोर्ट अपने कोर के लिए भेजे गए सॉकेट खाली करता है।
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

  // स्वीकृत सॉकेट को छोड़ने से सभी गार्ड रिलीज़ होते हैं, और लोड-टेबल शून्य हो जाती है।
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

## डिज़ाइन पृष्ठभूमि

क्रॉस-कोर संचार के दो सामान्य उपाय हैं: एक वैश्विक क्यु साझा करना, या प्रत्येक कोर जोड़ी के लिए स्वतंत्र चैनल बनाना। साझा क्यु को वैश्विक सिंक की आवश्यकता होती है, जितने अधिक कोर उतनी तीव्र कॉन्टेस्टन; स्वतंत्र चैनल कॉन्टेस्टन को एक कोर जोड़ी तक सीमित रखते हैं, परंतु `core_cnt²` रिंगों के स्लॉट-मेमोरी वास्तविक संचार-संभार से कहीं अधिक हो सकती है। `hio_mesh` स्वतंत्र चैनल की लॉक-रहित गुणवत्ता बनाए रखता है, साथ ही स्लॉट-आवंटन को प्रथम लेखन तक पुशकर करता है: निश्चित लागत केवल `core_cnt²` रिंग-हेड और `core_cnt` विजार्ड-गेट है, वास्तविक लागत सक्रिय दिगम जोड़ियों के साथ बढ़ती है। सुस्त कोर जोड़ियाँ न तो स्लॉट आवंटित करती हैं, न कैश-लाइन कॉन्टेस्टन उत्पन्न करती हैं।

स्लीप-एज डिज़ाइन दोनों पक्षों की असमान लागत को ध्यान में रखकर बनाई गई है। उत्पादक प्रत्येक संदेश पर केवल एक `light_barrier` और एक अवस्था-रीड चलाता है, `CORE_RUNNING` या `CORE_NOTIFIED` लक्षित पर सिस्टम-कॉल नहीं होता; उपभोक्ता प्रत्येक सस्पेंड पर केवल एक `heavy_barrier` चलाता है, और स्लीप-अवस्था में प्रविष्ट होने के बाद क्यु-रीचेक से लुप्त-विजार्ड विंडो को सील कर लेता है। केवल `CORE_SLEEPING` से `CORE_PENDING` तक क्लेम करने वाला उत्पादक ही बैकएंड-विजार्ड कॉल करता है, बैकएंड स्वीकार करने पर ही `CORE_NOTIFIED` प्रकाशित होता है; विफलता पर `CORE_SLEEPING` में वापस, आगामी उत्पादक की नोटिफ़िकेशन इस विजार्ड को फिर से प्रारंभ करेगी। `CORE_PENDING` पर टकराने वाला उत्पादक इसकी पुष्टि की प्रतीक्षा करेगा, अतः "क्लेम्ड परंतु कभी पहुँचा नहीं" को संचारित मानने की एज नहीं होगी। गेट को कोर-निजी कैश-लाइन में भरा जाता है, एक उत्पादक की नोटिफ़िकेशन पड़ोसी कोरों की स्लीप-अवस्था को इन्वैलिड नहीं करती।

सॉकेट प्लेसमेंट द्वितीय-क्रम एश्वरता चयन का उपयोग करता है: प्रत्येक बार केवल दो कोरों की लूज़ काउंट पढ़ी जाती है और हल्का चुना जाता है, वैश्विक लॉक की आवश्यकता नहीं, न ही सारे कोरों की ऐटमिक स्नैपशॉट। `CoreLoadTable` के काउंटर स्वतंत्र हैं, चयन परिणाम केवल प्लेसमेंट संकेत है, सिंक्रनाइज़ेशन बिंदु नहीं; वास्तविक सटीकता `OwnedConnGuard` द्वारा सुनिश्चित की जाती है, रिंग पूर्ण, रद्दीकरण और बंद होने पर एनvelope विघटन के समय सटीक रूप से एक आरक्षण रोलबैक होता है। सलेक्टर अवस्था पोर्ट के साथ अपने कोर पर रहती है, `PowerOfTwo` तथा `RoundRobin` स्थिर समय के हैं, `LeastLoaded` रेखीय स्कैन है।
