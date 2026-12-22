# hio_mesh

hio चालकालावकालीन च्या क्रॉस-कोर संवाद पातळी, सामायिक स्मृती बहुकोर आणि थ्रेड-बाधक चालकालावकालीन साठी. ती प्रत्येक कोर जोडीसाठी एक दिशात्मक एका-उत्पादक-एका-वाटका चॅनेल धरून ठेवते, प्रत्येक कोरसाठी बाह्य उत्पादकांनी समांतर लिहिता येण्याजोगा इनबॉक्स ठेवते, आणि स्लीप-एजद्वारे क्रॉस-कोर जागरांचा समन्वय साधते.

चॅनेल आणि इनबॉक्सच्या वरती तीन उपप्रणाली पेश केल्या जातात: `SockDispatcher` लिसनिंग बाजूकडून मिळालेले अनबाउंड सॉकेट लोडनुसार विविध कोअरमध्ये वितरित करतो; `SpawnHub` प्रत्येक कोअरसाठी इनबॉक्स तयार करून त्यांना worker व client मध्ये विभागतो, `SpawnClient::spawn_on` `!Send` future निर्दिष्ट कोअरवर चालवण्यासाठी पाठवतो; `Sharded<T>` प्रत्येक कोअरसाठी स्वतंत्र थ्रेडवर `!Send` सेवा-इंस्टन्सची एक प्रत ठेवतो आणि कोअर-ओलांडून कॉल करण्याचा प्रवेशबिंदू उपलब्ध करून देतो. `Sharded` थेट प्रत्येक शार्डमधील `SpawnInbox` आणि वेक स्लॉट `WakeSlot` वापरतो, `SpawnHub` किंवा `WakeMatrix` च्या माध्यमातून जात नाही. या सर्व पथांमध्ये केवळ मालकी हस्तांतरित केली जाते, टास्कची स्थिती सामायिक केली जात नाही.

## मुख्य वैशिष्ट्ये

- आलसी वाटप असलेले दिग्दर्शित SPSC मॅट्रिक्स: `MeshSpscMatrix::new(core_cnt, ring_cap)` फक्त `core_cnt²` इतक्या `CachePad<LazySpscRing<T>>` शीर्षकांचे वाटप करते, तर स्लॉट अरे पहिल्यांदा लेखन झाल्यावरच वाटप केले जातात. ज्या दिग्दर्शित जोड्यांमध्ये संप्रेषण झालेले नाही आणि कर्णरेषेवरील वापरात नसलेले घटक स्लॉट मेमरी घेत नाहीत. `CachePad` x86_64 आणि aarch64 वर 128 बाइट्सने संरेखित असते, त्यामुळे शेजारील दिग्दर्शित जोड्या एकमेकांशी कॅश लाइनसाठी संघर्ष करत नाहीत. मॅट्रिक्स `!Sync` आहे; `split` प्रत्येक कोअरसाठी अद्वितीय `CoreEndpoint` वेगळा करतो; एंडपॉइंट `Send` परंतु `!Sync` असल्यामुळे प्रत्येक रिंगला एकच निर्माता थ्रेड आणि एकच ग्राहक थ्रेड असल्याची हमी मिळते.
- सेगमेंटेड, बॉक्सलेस MPSC इनबॉक्स: `MpscInbox<T>` मूल्ये थेट `hio_queue::MpscSeg<T>` मध्ये ठेवतो; पहिल्या क्यू-मध्ये टाकण्यापूर्वी कोणतीही आवंटना केली जात नाही. स्थिर ट्रॅफिकमध्ये 64-सलॉट ब्लॉक पुनर्वापरले जातात आणि दोन ब्लॉक रिझर्व्ह ठेवले जातात, त्यामुळे प्रत्येक संदेशासाठी आता बॉक्सिंग करावी लागत नाही. क्यूमध्ये टाकताना आधी `pending_cnt.fetch_add(1, Release)` करून नंतर मूल्य लिहिले जाते; स्लीप-एजवरील पुनर्जाचेकात प्रकाशित होत असलेले घटक चुकता जात नाहीत. `try_pop` ने घेतल्यानंतर `fetch_sub(1, Release)` केले जाते; आधीच आरक्षित पण अद्याप प्रकाशित न झालेला घटक आढळल्यास रांगेत थांबण्याऐवजी बैकऑफ केला जातो, `trim_spare` ने रिझर्व्ह ब्लॉक परत करता येते. प्रोड्यूसर हँडल `MpscPush<'_, T>` आणि `InboxTx<T>` मध्ये `Sync` अंमलबजावणी केल्याने अनेक प्रोड्यूसर एकत्र लिहू शकतात; `InboxRx<T>` आणि `MpscInbox` एका-बाइट लॉकलेस वेक स्लॉट `InboxWaker` च्या साहाय्याने शून्य-पोलिंग `recv_async` आणि `drain_async` पुरवतात.
- स्लीप-एज जागर: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` या चार अवस्थांनी दोन्ही बाजूंचा समन्वय साधतो, स्थिती-यंत्र `hio_queue::SleepGate` पुनर्वापर करते, चालक व इतर hio घटकांशी एकाच Dekker एज बंद करते. उत्पादक आधी संदेश प्रकाशित करतो, `light_barrier` चालवल्यानंतर अवस्था वाचतो; फक्त `CORE_SLEEPING -> CORE_PENDING` ही किली एजच `RemoteWake` करून कर्नलमध्ये जाते, backend स्वीकारल्यानंतर `CORE_NOTIFIED` लावते. `CORE_PENDING` वर आडखळ झालेला उत्पादक या claim निश्चित होईपर्यंत वाट पाहतो, पोहोचलेली नसलेली claim notified मानत नाही; जागर अयशस्वी झाल्यास एज `CORE_SLEEPING` कडे परतवतो, पुढील उत्पादक (किंवा caller retry) जागर पुन्हा प्रारंभ करतो. वाटका `prepare_sleep` आधी स्लीप-अवस्थेत जातो (ही कृती संपूर्ण प्रक्रिया write buffer flush साठी एकत्रित), मग रांग पुन्हा तपासतो, खरोखर काम नसल्यासच suspend परवान; suspend परत आल्यानंतर `finish_sleep` चालवतो. `WakeMatrix<R>` प्रत्येक कोरसाठी स्वतंत्र cache-line-aligned gate ठेवतो, `new` ने स्वतंत्र अवस्था उभारता येते, `new_with_state` ने चालकाच्या `CoreState` सामायीकृत करता येते.
- दूरस्थ रीत्या `!Send` future चालवणे: `SpawnClient::spawn_on` च्या निर्बंधांमध्ये `F: AsyncFnOnce() -> T + Send + 'static` आणि `T: Send + 'static` यांचा समावेश आहे. क्लोजरचे पर्यावरण व आउटपुट थ्रेड-ओलांडून उपलब्ध असणे आवश्यक आहे; लक्ष्य कोअरमध्ये क्लोजरने तयार केलेले future `!Send` असू शकते आणि त्यात `Rc`, `Cell`, `RefCell` धारण करता येतात. लक्ष्य कोअरवरील थ्रेड `CoreContext` मध्ये प्रवेश केल्यानंतर क्लोजर चालवले जाते आणि `try_spawn_local` वापरून future शेड्युल केले जाते; panic पकडून ते `MeshError::TaskPanicked` मध्ये रूपांतरित केले जाते. परिणाम `RemoteJoinHandle<T>` द्वारे परत केला जातो; हा हँडल `hio_queue::Oneshot` लॉकलेस, सिंगल-व्हॅल्यू चॅनेलवर आधारित आहे. लक्ष्य कोअर परिणाम प्रकाशित करताना लॉक घेत नाही, त्यामुळे मूळ कोअर, तिसऱ्या कोअर किंवा बाह्य एक्झिक्युटरमधून प्रतीक्षा करता येते. हँडल ड्रॉप केल्याने केवळ प्रतीक्षा काढली जाते, टास्क रद्द होत नाही. टास्क आधी क्यूमध्ये टाकला जातो आणि नंतर वेक केला जातो; त्यामुळे `spawn_on` हे `(RemoteJoinHandle<T>, Result<()>)` परत करते — बाह्य भाग केवळ टास्क क्यूमध्ये टाकला गेला नसल्याचे दर्शवतो, आंतरिक भाग क्यूमध्ये टाकलेल्या टास्कच्या वेकिंग परिणामाची माहिती देतो. वेकिंग अपयशी झाल्यास `MeshError::WakeFailed` परत केले जाते; टास्क अद्याप इनबॉक्समध्ये असतो, हँडल वैध राहतो. कॉलर `SpawnClient::notify` वापरून वेकिंग पुन्हा प्रयत्न केल्यानंतर हँडलवर नेहमीप्रमाणे await करून परिणाम मिळवू शकतो — पुन्हा सबमिट करण्याची किंवा परिणाम हरवण्याची गरज नाही.
- सममित शार्डेड कंटेनर: `Sharded<T>` प्रत्येक कोअरसाठी स्वतंत्र थ्रेडवर `!Send` सेवा-इंस्टन्सची एक प्रत तयार करतो. `invoke_on` / `invoke_on_all` / `map_reduce` कोअर-ओलांडून कॉल करून परिणाम एकत्रित करतात; `stop` आधी टास्क रिकामे करून नंतर प्रत्येक प्रत स्वतंत्रपणे रिलीज करतो. `invoke_on` केवळ एकदा वेक सिग्नल पाठवतो: टास्क संबंधित शार्डच्या `SpawnInbox` मध्ये लिहिल्यानंतर, शार्डचा स्वतःचा रूट वेकर लक्ष्य Future चिन्हित करून लूपला एकाच वेळी वेक करतो. शार्डचा लूप आणि स्टॉप सिग्नल एकाच आंतरिक लॉकलेस वेक स्लॉट `WakeSlot` चा वापर करतात; जुना वेकर बदलताना त्याला केवळ रिटायरमेंट लिंकड लिस्टमध्ये जोडले जाते आणि स्लॉट डिस्ट्रक्ट होतानाच मेमरी मुक्त केली जाते. स्टार्टअप प्रवेशबिंदू तीन स्तरांत आहेत: `start_with` युनिट पॅरामीटरने सुरू होतो; `start_with_arg` प्रत्येक कोअरसाठी पॅरामीटर स्वीकारतो; `start_with_enter` ड्रायव्हर तयार झाल्यानंतर वर्क थ्रेडसह अंतपर्यंत टिकणारा एंटरी गार्ड इंस्टॉल करतो, जो `init` व सर्व कॉल ओव्हरराइट करतो. `start_with_enter_tick` शार्डेड एक्झिक्युटरला कॉलरच्या रनटाइममधील टायमर टिकचा वापर सुरू ठेवू देतो. `core_cnt`, `stop` आणि `stop_blocking` अनुक्रमे शार्डची संख्या तसेच अॅसिंक्रोनस किंवा सिंक्रोनस बंदीची स्थिती क्वेरी करतात.
- सॉकेट डिस्पॅचिंग: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` कोअरची संख्या, रिंग क्षमता, वेक मॅट्रिक्स आणि निवड धोरण निश्चित करतो. `split` प्रत्येक कोअरसाठी एक `SockCorePort`, सामायिक `Arc<CoreLoadTable>` आणि `Arc<WakeMatrix<R>>` देतो. `CoreLoadTable` मध्ये प्रत्येक कोअरसाठी कॅश-लाइन-अलाइन केलेला एक `AtomicU32` असतो. `SelectPolicy::PowerOfTwo` केवळ दोन रिलॅक्स्ड रीड करून स्थिर वेळेत लक्ष्य निवडतो; `RoundRobin` पोर्ट-निवासी कर्सर वापरतो; `LeastLoaded` रेषीयपणे स्कॅन करतो. रँडम इनपुटस्रोत म्हणून `fastrand::Rng` वापरले जाते आणि सीड कॉलरकडून दिले जाते. प्रत्येक डिस्पॅचमध्ये आधी `OwnedConnGuard::acquire` वापरून लक्ष्य लोड-सलॉट व्यापले जाते; रिंग भरली असल्यास, कॅन्सल किंवा बंद झाल्यास एनव्हलप डिस्ट्रक्ट होताना ही व्यवस्था स्वयंचलितपणे रोलबॅक होते. लक्ष्य कोअर `try_recv_from` किंवा `drain_inbox` वापरून `AdoptedSock<S>` मिळवतो. सॉकेट जिवंत असताना लोड-काउंट कायम राहतो; गार्ड रिलीज झाल्यानंतर संबंधित कोअरचा काउंट एकाने कमी होतो, इतर कोणताही कनेक्शन नसल्यास तो शून्य होतो. `dispatch_to` थेट निर्दिष्ट कोअरवर पाठवतो; `try_recv_envelope_from` गार्डसह `SockEnvelope<S>` परत घेतो. `new_from_remote_li` प्रत्येक कोअरचा वेक हँडल वापरून थेट डिस्पॅचर तयार करतो; `load_table` / `wake_gate` / `has_pending` वर्क थ्रेडने क्वेरी करण्यासाठी उपलब्ध आहेत.

## फाइल विन्यस

- `src/lib.rs`: मॉड्यूल घोषणा, क्रेट रूट री-एक्सपोर्ट्स, क्रेट-स्तरीय दस्तऐवज आणि ग्लोबल lint निर्बंध.
- `src/error.rs`: `MeshError` चे अपयशाचे विविध व्हेरियंट्स आणि `Result<T>` उपनाम.
- `src/spsc.rs`: `MeshSpscMatrix` आणि प्रति-कोअर एंडपॉइंट `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` आणि निर्माता हँडल `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` चार-अवस्था एज व `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` व `hio_queue::Oneshot`-आधारित `RemoteJoinHandle`.
- `src/sharded/`：`Sharded<T>` सममित शार्डेड कंटेनर, ज्यात प्रत्येक शार्डचा इनबॉक्स, वेकअप स्लॉट, स्टार्टअप हँडशेक, स्टॉप सिग्नल आणि वर्कर थ्रेड जीवनचक्र समाविष्ट आहे; वर्कर थ्रेड स्टॅकची किमान मर्यादा रनटाइमशी एकरूप आहे.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` आणि `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` फ्युचर दूरस्थ चालविणे आणि प्रति-कोअर सॉकेट वितरण यांचे संपूर्ण प्रात्यक्षिक.

## वापर व इंटरफेस

खालील संपूर्ण, चालवता येण्याजोगे उदाहरण `examples/spawn_dispatch.rs` शी संबंधित आहे:

```rust
//! वर्क कोरवर `!Send` future चालवणे आणि mesh मधील विविध कोरमध्ये सोकेट्स डिस्पॅच करणे.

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

/// दूरस्थ spawn केलेला वर्क कोर स्वीकारणे.
const SPAWN_CORE: usize = 0;

/// डिस्पॅचरला दिलेल्या सोकेट्सची संख्या.
const CONN_CNT: usize = 16;

/// डिस्पॅचरकडून कवर केलेली कोर संख्या.
const CORE_CNT: usize = 3;

/// ring क्षमता: प्रत्येक डिस्पॅच केलेला सोकेट समर्थित करता येतो, रांग भरल्यामुळे rollback होत नाही.
const RING_CAP: usize = CONN_CNT;

/// प्रत्येक round मध्ये वर्क थ्रेडने हाताळलेल्या jobs व tasks चे बजेट.
const BUDGET: usize = 32;

/// रेषीय सोकेट सिम्युलेशन: `Copy` नाही, म्हणून डिस्पॅच करताना खऱ्या descriptor सारखा move होतो.
struct MockUnboundSock {
  /// फाइल descriptor नुसारचा एकमेव ओळख.
  fd_id: usize,
}

/// सोकेट ओळखीवरून निघणारी निश्चित प्रतिरोधावती address.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// अ-सीमित चॅनेलद्वारे आधारित जागराचा handle.
///
/// स्लीप पुनरीक्षण व suspend दरम्यान पाठवलेला जागर रांगेत राहतो, त्यामुळे
/// वर्क थ्रेड आधीच झालेल्या notification वर block होत नाही.
#[derive(Clone)]
struct ParkWake {
  /// suspend केलेला वर्क थ्रेड जागवणे.
  tx: Sender<()>,
}

impl ParkWake {
  /// वर्क थ्रेडकडे असलेला receive टोक व त्याचा संबंधित handle तयार करणे.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// कधीही suspend न होणारा कोर साठी handle तयार करणे.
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

/// expect करणाऱ्या थ्रेडच्या suspend मुक्त करणारा लोकल task जागरा.
struct ThreadWake {
  /// `block_on` मध्ये block केलेला थ्रेड.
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

/// कॉल करणारा थ्रेडवर `fut` पूर्ण होईल तोवर चालवणे.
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

/// एका कोरसाठी निलंबित jobs व लोकल tasks drain करणे, `stop` set होईल तोवर.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` आधी रांगेत असलेले jobs चालवतो, मग स्लीप gate च्या full barrier पासून
    // इनबॉक्स व लोकल रांग पुन्हा तपासतो, मग suspend करणे परवान.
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

/// `SPAWN_CORE` वर `!Send` future चालवून निकालची वाट पाहणे.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // आंतरिक परिणाम कतारेत टाकलेल्या कार्याचा वेकअप निकाल नोंदवतो; जरी वेकअप पुन्हा करणे आवश्यक असले तरी हँडल वैध राहते.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // दोन `Rc<Cell>` स्थानिक चल या future ला `!Send` करतात; दोन्ही फक्त
      // वर्क कोरवर तयार व वापरले जातात, कॉल करणारा थ्रेडवर कधीही नाही.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // suspend केलेला वर्क थ्रेड सोडवा, त्याच्या loop मध्ये stop flag पाहण्यासाठी.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// द्वितीय random selection ने सिम्युलेटेड सोकेट्स डिस्पॅच करून load discharge तपासणे.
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

  // कोर 0 acceptor म्हणून: प्रत्येक सोकेट द्वितीय random
  // policy ने निवडला जातो, आणि target कोरच्या directed ring मधून move होतो.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // प्रत्येक port स्वतःच्या कोरकडे पाठवलेले सोकेट्स drain करतो.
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

  // स्वीकारलेले सोकेट्स टाकून सर्व guards सोडवतो आणि load तालिका शून्य करते.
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

## रचनेची पार्श्वभूमी

क्रॉस-कोर संवादासाठी दोन प्रचलित पद्धती: एक global रांग सामायिक करणे, किंवा प्रत्येक कोर जोडीसाठी स्वतंत्र चॅनेल उभारणे. सामायिक रांगला global sync हवा असतो, कोर जितके जास्त तितका contention जास्त; स्वतंत्र चॅनेल contention एक जोडीवर मर्यादित करतो, पण `core_cnt²` ring चे slot memory खरे संवाद प्रमाणापेक्षा खूप जास्त असू शकते. `hio_mesh` स्वतंत्र चॅनेलचा lock-free स्वभाव टिकवून slot allocation पहिल्या write पर्यंत पुसट करतो: fixed खर्च फक्त `core_cnt²` ring headers व `core_cnt` जागर gates, वास्तविक खर्च active directed जोड्यांसह वाढतो. निष्क्रिय कोर जोडी कोणतेही slot allocate करत नाही, नक्कीच cache-line contention निर्माण करत नाही.

स्लीप-एजचा डिझाइन दोन्ही बाजूंच्या खर्चाची asymmetry ध्यावात घेते. उत्पादक प्रत्येक संदेशावर फक्त एकदा `light_barrier` व एकदा अवस्था read करतो, `CORE_RUNNING` or `CORE_NOTIFIED` target system call trigger करत नाही; वाटका प्रत्येक suspend ला फक्त एकदा `heavy_barrier` करतो, स्लीप-अवस्थेत गेल्यानंतरची रांग पुनरीक्षणाने lost-wake window बंद करतो. फक्त `CORE_SLEEPING` पासून `CORE_PENDING` claim केलेला उत्पादकच backend जागरा कॉल करतो, backend स्वीकारल्यानंतर `CORE_NOTIFIED` प्रकाशित करते; अयशस्वी झाल्यास `CORE_SLEEPING` कडे परततो, पुढील उत्पादकांची notification हा जागर पुन्हा प्रारंभ करते. `CORE_PENDING` मधील in-flight claim वर आडखळ झालेला उत्पादक तो निश्चित होईपर्यंत वाट पाहतो, म्हणून "claim झाले पण कधीही पोहोचले नाही" ही एज notified मानली जात नाही. gate प्रति कोर स्वतंत्रपणे cache-line भरते, एका उत्पादकाची notification जवळच्या कोरच्या स्लीप-अवस्थाला invalidate करत नाही.

सॉकेट प्लेसमेंटसाठी पॉवर-ऑफ-टू यादृच्छिक निवड वापरली जाते: प्रत्येक वेळी फक्त दोन कोअरच्या रिलॅक्स्ड मोजण्या वाचल्या जातात आणि त्यापैकी हलकी निवडली जाते; ग्लोबल लॉक किंवा सर्व कोअरचा अॅटॉमिक स्नॅपशॉट आवश्यक नसतो. `CoreLoadTable` मधील मोजण्या एकमेकांपासून स्वतंत्र आहेत आणि निवडीचा निकाल हा प्लेसमेंटचा संकेत आहे, सिंक्रोनायझेशन बिंदू नाही; खरी योग्यता `OwnedConnGuard` द्वारे सुनिश्चित केली जाते—रिंग भरणे, रद्द करणे आणि बंद करणे या सर्वांमध्ये एन्व्हलप नष्ट होताना ताबा अचूक एकदाच रोलबॅक होतो. सिलेक्टरची स्थिती पोर्टसोबत त्या कोअरमध्येच राहते; `PowerOfTwo` आणि `RoundRobin` स्थिर वेळात चालतात, तर `LeastLoaded` रेषीय स्कॅन करतो.
