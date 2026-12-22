# hio_chan

hio ची चॅनल लायब्ररी: एकच lock-free रांग कर्नाल block endpoints आणि async endpoints दोन्ही प्रदान करते.

चॅनल तयार केल्यावर static प्रकार ठरवला जातो; endpoints zero-copyने दिशा बदलू शकतात. suspend व wake साठीच्या wait node चे future ला किंवा caller stack frame वर स्थिरपणे ठेवले जाते, सामान्य send/receive मध्ये heap memory allocation होत नाही.

## कार्यक्षमता मूल्यमापन

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- Stack-fixed wait node: `SingleWait` चॅनल कर्नालमध्ये inline केलेले असते, `WaitNode` थेट `RecvFut`, `SendFut` च्या field म्हणून असते, async suspend व blocking suspend एकाच state machine वापरतात, wait path मध्ये boxing होत नाही.
- Static प्रकार: `spsc`, `mpsc`, `mpmc` compile-time वर रांग implementation, production व consumption कार्डीनालिटी व wait registry निवडतात; `Single` व `Multi` handles clone होऊ शकतात का व cross-thread share करतात का ते ठरवतात.
- Blocking व async endpoints परस्वरूपी: चार construction combinations blocking send/receive, async send/receive व hybrid send/receive कव करतात; `into_async`, `into_blocking` कर्नालचा ownership थेट हस्तांतरित करतात, data copy करत नाहीत.
- एकदाच atomic read-modify-write असलेली one-shot चॅनल: `oneshot` sender व receiver चे स्वतःचे exit flags वापरून कर्नालचा ownership ठरवतो, पूर्ण झालेल्या round ला receiver वर atomic operation नाही; `OneshotPool` कर्नाल reuse करून repeated allocation टाळतो.
- Close broadcast: `NullQueue` message carry करत नाही, फक्त सर्व senders close झाले याची broadcast करते; `CloseHandle` clone होऊ शकते, शेवटची handle free होऊन किंवा explicit `close` झाल्यावर receiver wake होतो.
- Compact wait group: `WaitGroup` wait bit, guard count व owner count एका 64-बिट atomic word मध्ये pack करते, `guard` व guard destructor प्रत्येकी एक atomic update करतात; `InlineWaitGroup` थेट embed करता येते.
- निवड-मार्गाची प्रिमिटिव्ह्ज: `Select` बिटमॅपद्वारे जास्तीत जास्त 64 चॅनल्सच्या आगमन घटना नोंदवते; मर्यादा ओलांडल्यानंतर गरजेनुसार ओव्हरफ्लो शब्द जोडले जातात. ते ब्लॉकिंग आणि असिंक्रोनस प्रतीक्षा दोन्हींना आधार देते. सक्रिय स्लॉट्स एकाच प्रकाराचे असताना संपूर्ण फेरीचे स्कॅन एकाच मोनोमॉर्फिक फंक्शनमध्ये पूर्ण होते. `TypedSelect` सिग्नेचरमध्ये रिसीव्हरचा प्रकार निश्चित करते, रनटाइमवर `Select` प्रमाणेच राऊंड-रॉबिन निवड-मार्ग वापरते आणि फक्त टाइप पॅरामीटरद्वारे कंपाइल-टाइमला वेगळ्या प्रकारचे रिसीव्हर नाकारते; `Multiplex` प्रत्येक चॅनलच्या वजनानुसार समरूप चॅनल्स ड्रेन करते.
- Same-thread चॅनल: `*_local_async` `!Send` endpoints परत देते, compiler दोन्ही ends एकाच thread वर राहिल्याची हमी देते, कर्नाल त्यामुळे सर्व cross-core wake fences बंद करते.
- प्लॅटफॉर्म आणि क्षमतेनुसार जागृती प्रोटोकॉल निवडा: क्रॉस-थ्रेड एंडपॉइंट तयार करताना `barrier::light_barrier_free()` आणि क्षमतेनुसार प्रोटोकॉल ठरवला जातो. Linux मध्ये `membarrier` त्वरण नोंदवलेले आहे; Windows वर मोठ्या क्षमतेचे आणि असीमित एंडपॉइंट्ससाठी "हॉट-पाथ शून्य-हार्डवेअर फेन्स + स्टॉप-अप साइडवरील एकदा प्रक्रिया-स्तरीय रिफ्रेश" असा असममित प्रोटोकॉल वापरला जातो. लहान क्षमता (`cap <= ASYNC_SC_MAX_BOUND`, 256) आणि इतर प्लॅटफॉर्मवर सममित SC कायम राहते; `shared::async_sc_bounded` पाहा.
- पर्यायी runtime integration: `rt` enable केल्यावर, same-core wake 0-atomic LIFO enqueue करते, timeout 4KB timer wheel reuse करते, व 1Hz hook ने segmented queue च्या free blocks reclaim करतो.

## Feature gating

- डीफॉल्ट बिल्ड (रिक्त वैशिष्ट्ये): चॅनेल, ब्लॉकिंग आणि अॅसिंक्रोनस एंडपॉइंट्स, रूटिंग, वेट ग्रुप्स, वन-टाइम चॅनेल आणि क्लोज ब्रॉडकास्ट
- `rt` (डीफॉल्ट नसलेले): [hio_exec](https://docs.rs/hio_exec) समाविष्ट केले; अॅसिंक्रोनस एंडपॉइंट्ससाठी `send_timeout`, `recv_timeout` तसेच `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` आणि UI जागृती गेट जोडले
- `spin-stats` (डीफॉल्ट नसलेले): थ्रेड-लोकल सिलेक्टर काउंटर्स (`spin_stat::Stats`, `take` आणि `record_*`) आणि `hio_queue/spin-stats` फॉरवर्डिंग; रूटर थ्रेडनुसार स्लॉट-डिटेक्शनची संख्या नोंदवतो; डीफॉल्टनुसार बंद असताना काउंटिंग ओव्हरहेड शून्य असतो

`rt` मोड्यूल स्वतः `pub(crate)` असून बाहेर उघडले जात नाही; सक्षम केल्यान फक्त crate मुळावरून `TrimSpare` निर्यात होते, UI जागारावाटा `ui_wake` मोड्यूल आणि `ChanUiGate` मध्ये निर्यात होते.

Async endpoints `rt` वर अवलंबून नाहीत: `send`, `recv` zero-boxing futures तयार करतात, `send_with_timer`, `recv_with_timer` कोणतीही timer future स्वीकारतात.

## फाईल लेआउट

- `src/lib.rs`: module declarations, endpoint व error type re-exports, तसेच `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` unified traits.
- `src/error.rs`: चॅनल operations व timeout error types.
- `src/block_tx.rs`: blocking sender `Tx`, `MTx` व `WeakTx`.
- `src/block_rx.rs`: blocking receiver `Rx`, `MRx`, `WeakRx` व iterator views.
- `src/async_tx.rs`: async sender `AsyncTx`, `MAsyncTx` व zero-boxing send future `SendFut`.
- `src/async_rx.rs`: async receiver `AsyncRx`, `MAsyncRx` व zero-boxing receive future `RecvFut`.
- `src/local.rs`: same-thread endpoints `LocalTx`, `LocalRx` व `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer constructor, तसेच `Ring`, `One`, `Seg` kind aliases.
- `src/mpsc.rs`: मल्टी-प्रोड्यूसर, सिंगल-कंझ्युमर कंस्ट्रक्टर्स तसेच `Ring`, `One`, `Seg`, `SegFifo` आणि `Null` प्रकारांचे अलियासेस.
- `src/mpmc.rs`: मल्टी-प्रोड्यूसर, मल्टी-कंझ्युमर कंस्ट्रक्टर्स तसेच `Ring`, `One`, `Seg`, `SegFifo` आणि `Null` प्रकारांचे अलियासेस.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` static प्रकार definitions.
- `src/shared.rs`: `ChanShared` कर्नाल, 128-बाइट cache line ने queue व cold refcount वेगळे ठेवते.
- `src/wait/`: प्रतीक्षा नोंदवृत्त `WaitReg`, ब्लाकिंग नोड `BlockNode`, भविष्यात निश्चित करता येणारे सिंकरोनस नोड `WaitNode` आणि इनलाइन `SingleWait`.
- `src/wait_multi.rs` : बहु-प्रतीक्षावासीं पंजीपत्र `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` आणि `SelectRx`, सिंकरोनस प्रवेश आणि स्लॉट अंमलबजावणीसह.
- `src/typed.rs`: `Select` चे एकाच प्रकाराचे रूपांतर `TypedSelect` व `TypedToken`, टायप पॅरामीटरद्वारे कंपाइल टाइमवर स्वीकारक निश्चित करते.
- `src/sel_state.rs`: `Select` व `Multiplex` दोन्ही वापरणारी lock-free arrival bitmap व wait state.
- `src/mux.rs`: weighted batch drain `Multiplex`, `Mux` व `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: one-shot चॅनल `OneshotTx`, `OneshotRx` व कर्नाल पूल `OneshotPool`.
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` व `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` व `WaitGuard`.
- `src/stream.rs`: timer race helpers व reusable `AsyncStream`, `AsyncSink` poll state.
- `src/rt.rs`: `rt` विशेषताखालील खाजगी मोड्यूल, जो `TrimSpare` आणि सुचल ब्लॉक वसुली हुक प्रदान करतो; फक्त crate मुळावरून `TrimSpare` निर्यात होते.
- `src/ui_wake.rs`：`rt` फीचरखाली एकतर्फी UI वेक-अप गेट `ChanUiGate`, जो [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) मधील `SleepGate` पुनर्वापरतो.
- `src/spin_stat.rs`: `spin-stats` वैशिष्ट्याखालील थ्रेड-लोकल सिलेक्टर काउंटिंग मॉड्यूल (`Stats`, `take` आणि `record_*`).
- `examples/basic.rs`: blocking select व blocking-to-async चा पूर्ण demo.
- `examples/typed_select.rs`: सम प्रकाराच्या चॅनल्स साठी `TypedSelect` blocking select demo.
- `examples/mem_audit.rs`: idle चॅनल resident memory मोजते, construct, single send व drain नंतर अशा तीन भागांत allocation events report करते.

## वापर व interface

खालील संपूर्ण उदाहरण `examples/basic.rs` शी संबंधित आहे:

```rust
//! blocking व async mixed hio_chan, Select routing व rt timeout चा demo.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. Blocking MPSC व cross-OS-thread multi-channel Select.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. Blocking producer -> async hio_exec receiver, 4KB timer wheel timeout ने.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

Demo दोन lines print करते: `blocking select received: ["alpha", "beta"]` (क्रम दोन producer threads च्या sequence वर अवलंबून) व `hybrid async value: 42`. दुसऱ्या भागाला `rt` feature enable करावे लागते.

### Constructors

`hio_chan::spsc`, `mpsc`, `mpmc` प्रत्येक खालील functions export करतात:

- `bounded_block(cap)`: bounded ring, blocking sender व blocking receiver.
- `bounded_async(cap)`: bounded ring, async sender व async receiver.
- `bounded_block_async(cap)`: bounded ring, blocking sender व async receiver.
- `bounded_async_block(cap)`: bounded ring, async sender व blocking receiver.
- `one_block()`, `one_async()` : क्षमता 1 असलेली हस्तांतरण-सारणी.
- `unbounded_block()`, `unbounded_async()` : असीमित विभागित-सारणी.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: unbounded segmented queue ची global FIFO variant (`SegFifo`), ticket number वापरून सर्व producers मध्ये व handle cross-thread move नंतरही receive order guarantee करते, खर्च म्हणजे multiple producers एका ticket line share करतात. `mpmc` व `mpsc` दोन्ही हे provide करतात.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` व `mpsc` ची same-thread चॅनल, `LocalTx` व `LocalRx` परत देते.
- `mpsc` व `mpmc` मध्ये `null_block()`, `null_async()`: close broadcast चॅनल, `CloseHandle` व receiver परत देते.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` आणि `new::<F, S, R>()`: कस्टम `Flavor` वरून एंडपॉइंट तयार करणे; `build_sc` दोन्ही टोकाला जागारा प्रोटोकॉल बलादेशाकरीत करतो.

कंडक्टर एंडपॉइंट जोडींचे पर्यायी नाव परत करतो: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` आणि `AsyncBlockPair<F>`; `spsc` आणि `mpsc` मध्ये समथ्रेडचा वेगळा `LocalPair<F>` आहे.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` व `mpsc::unbounded_local_async()` मधील `Seg` हे producer thread-wise lane केलेले unbounded queue आहे: एकाच producer thread मधील sends strict FIFO असतात, विभिन्न producers मध्ये order guarantee नाही. Lanes threads वर आधारित आहेत sender handles वर नाही, त्यामुळे एका `MTx`, `MAsyncTx` handle ला दुसऱ्या thread वर move केल्यावर, त्या handle ने पूर्वी पाठवलेले messages नव्या thread ने पाठवलेल्या messages पेक्षा उशिरा receive होऊ शकतात. Cross-thread move नंतरही single-handle order राखायचा असेल तर त्या handle ला एका thread वर fixed करून send करा, किंवा स्वतः sync करून send करा.

Global order हवा असेल तर `mpsc::unbounded_block_fifo()` किंवा `mpsc::unbounded_async_fifo()` (`SegFifo`) वापरा: हे single ticket chain राखते, receiver सर्व producers चे messages send order मध्ये पाहते, handle cross-thread move होऊनही order बिघडत नाही; खर्च म्हणजे multiple producers प्रत्येक message send करताना एकाच ticket cache line वर contend करतात, throughput producers ची संख्या वाढल्यास कमी होतो. Priority throughput व single-thread order मर्यादित असल्यास default `Seg` वापरा.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` मधील `Seg`ही producer thread-wise lanes वर आधारित आहे: 16 स्वतंत्र `MpmcSeg` lanes प्रत्येक multiple producers व multiple consumers handle करतात, consumers lanes मध्ये rotation scan करतात. एकाच producer thread मध्ये FIFO, विभिन्न producers मध्ये order नाही; handle cross-thread move चे परिणाम `mpsc` सारखेच. Single-handle cross-thread order किंवा global ticket order हवा असेल तर `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) वापरा, हे single `tail`/`head` chain वर परत जाते, खर्च म्हणजे सर्व threads एकाच ticket-number line वर contend करतात.

दोन मुद्दामुळे `Seg` च्या 16 लैन्स आवश्यकतेनुसार स्थापन केल्या जातात; प्रत्येकी फक्त 1 / 2 पर्यायी ब्लॉक कॅश होतात. रिकाम्या चॅनेलची स्थायी रचना सुमारे 1.2 KB (MPSC) व 0.9 KB (MPMC) असते; एकल-लैन `SegFifo` सुमारे 2.0 KB व 1.4 KB (`u64` प्रलोडन). वापरले जाणाऱ्या नसलेल्या लैन्सना संप्रेषण-ब्लॉक नियुक्त केले जात नाही; प्रत्येक निर्माता-लैन पहिल्या पाठवण्याच्या वेळीच बाह्य-आवरण स्थापन करून पहिला ब्लॉक नियुक्त करतो (`u64` मध्ये आवरण 512 बाइट, ब्लॉक 2072 / 1024 बाइट); उपभोक्ता `used` बिटमॅपनुसार स्कॅन करतो, एकल निर्माता उच्च क्रमांकित लैनवर असला तरी फक्त एकच लैन तपासतो. चॅनेल बरेच असून पाठवणारे थ्रेड्स कमी असताना `Ring` किंवा `SegFifo` यांचे प्राधान्य द्या.

### Blocking endpoints

`Tx`, `MTx` हे `try_send`, `send`, `send_timeout`, `send_batch` आणि `send_batch_vec` प्रदान करतात; `Rx`, `MRx` हे `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` प्रदान करतात.

दोन्ही ends मध्ये `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` query states उपलब्ध, `into_async` ने async endpoint मध्ये convert होते. `MTx`, `MRx` चे `downgrade` केल्यावर `WeakTx`, `WeakRx` मिळते, weak handles चॅनल lifetime वाढवत नाहीत.

### Async endpoints

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` हे `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` तसेच `send_with_timer`, `recv_with_timer` प्रदान करतात. `rt` सक्षम केल्यानंतर `send_timeout`, `recv_timeout`, `bind_ui_wake` आणि `register_reclaim` देखील उपलब्ध होतात. `MAsyncTx`, `MAsyncRx` च्या `downgrade` मधून `WeakAsyncTx`, `WeakAsyncRx` मिळतात; कमजोर हँडल चॅनेलचा आयुर्मान वाढवत नाही.

`AsyncTx`, `AsyncRx` एका वेटिंग-स्लॉट रजिस्टरचा वापर करतात; `send`, `recv` आणि त्यांचे टाइमिंग व्हरिएंट्स `&mut self` चा एक्सक्लूसिव्ह रिफरेंस घेतात, त्यामुळे एकाच एंडपॉइंटवर एकाच वेळी फक्त एक पेंडिंग future असू शकतो; `MAsyncTx`, `MAsyncRx` मल्टी-वेटर रजिस्टर वापरतात, तरीही ते `&self` घेतात आणि समकालिक प्रतीक्षा करू शकतात.

`AsyncStream`, `AsyncSink` तयार करताना अनुक्रमे `AsyncRx`, `AsyncTx` चा एक्सक्लूसिव्ह रिफरेंस घेतात (`new(&mut rx)`, `new(&mut tx)`), पॉलिंग फेरींमध्ये टिकून राहणारी future स्थिती जतन करतात, जी select लूपमध्ये पुनरावृत्तीने पाठवणी-प्राप्तीसाठी वापरली जाते.

### Same-thread चॅनल

दोन्ही ends एकाच thread वर वापरले असताना, wake protocol च्या fences फक्त overhead. `spsc::bounded_local_async`, `mpsc::bounded_local_async` इत्यादी constructors `LocalTx`, `LocalRx` परत देतात, त्यांचे `PhantomData<Rc<()>>` endpoints व `send`, `recv` ने तयार झालेल्या futures दोन्ही `!Send` असल्याची हमी देते, compiler cross-thread move reject करते, कर्नाल त्यामुळे `sc_fence`, `light_barrier` व park-edge fences skip करते.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// एकाच thread मध्ये direct non-blocking send/receive शक्य, alternating करताना कधीही suspend होत नाही.
tx.try_send(1).expect("space available");
assert_eq!(rx.try_recv().expect("enqueued"), 1);

// ring full असताना send future wake नोंदवतो, same-thread peer dequeue होण्याची वाट पहातो.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` मध्ये `try_send`, `send`, `try_send_batch` व state queries उपलब्ध, `LocalRx` मध्ये `try_recv`, `recv`, `try_recv_batch` व state queries उपलब्ध. `mpsc` चे `LocalTx` एकाच thread मध्ये `clone` होऊ शकते, `spsc` चे नक्कल करता येत नाही.

Same-thread endpoints मध्ये blocking send/receive, `into_blocking`, weak handles, `Select` registration व `register_reclaim` नाहीत: या interfaces कर्नाल दुसऱ्या thread ला देऊ शकतात किंवा cross-thread boundary introduce करतात, ज्या fence-free premise शी विरोधाभास निर्माण करते.

### Wake protocol

क्रॉस-थ्रेड एंडपॉइंटसाठी बंद करणाऱ्या Dekker एजेसचे दोन मार्ग आहेत; तयार करताना प्लॅटफॉर्म आणि क्षमतेनुसार दोघांपैकी एक निवडला जातो (`shared::async_sc` / `shared::async_sc_bounded`; ब्लॉकिंग आणि अॅसिंक्रोनस एंडपॉइंट्ससाठी हाच नियम लागू होतो, फक्त मिश्र रचनेत ब्लॉकिंग एंड असममित बाजूला निश्चित केला जातो):

- Asymmetric: hot path वर producer फक्त `light_barrier` करतो, Linux वर `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (किंवा Windows) register असल्यास ते `compiler_fence` असते, म्हणजे प्रत्येक message ला zero hardware fence; park side एका process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) पेलतो.
- Symmetric SC: दोन्ही ends publish व probe मध्ये प्रत्येकी एकदा `fence(SeqCst)` चालवतात, प्रत्येक message साठी सुमारे 7.5 ns, पण park ला process-level flush हवा नसतो.

असममित योजनेत प्रत्येक संदेशावरून दोन फेन्स बचत होतात, आणि किंमत फक्त खरोखर पार्क झाल्यावरच लागते. पार्क दर कमी असताना ती अधिक वेगाने काम करते (थ्रूपुट परिदृष्यात −25% −44%), पण पार्किंग सघन असताना 1.5–1.6 पटीने हरते (कॅपासिटी 1 ची पिंग-पोंग रचना). त्यामुळे मर्यादित टोकामधील डिफॉल्ट मूल्य असे आहे: `cap <= ASYNC_SC_MAX_BOUND` (256) असल्यास SC वापरले जाते, `cap > 256` आणि अनमर्यादित टोकांसाठी प्लॅटफॉर्म डिफॉल्ट असममित प्रोटोकॉल वापरले जाते; `Multiplex` प्रत्येक फ्लोने आपल्या स्वतःच्या कॅपासिटीनुसार बाजू निवडतो. `chan/rt_*_park` परिदृष्यांमध्ये `_asym` तुलना ओळ असते, `chan/rt_*_b100` परिदृष्यांमध्ये `_sc` तुलना ओळ असते, आणि `./tool/benchGuard.js` त्यांच्या मध्यमान गुणोत्तराद्वारे या नियमाच्या दोन्ही टोकांचे रक्षण करतो.

### Select / Routing

`Select::new(mode)` सिलेक्टर तयार करते; `add` हे `Result<usize, SelectError>` परत करते, यशस्वी झाल्यास स्लॉट क्रमांक समाविष्ट असतो; `remove` नोंद रद्द करते, तर `active_cnt` नोंदवलेल्या चॅनेल्सची संख्या मोजते. एकाच रिसीव्ह एंडपॉइंटला सिलेक्टरमध्ये कमाल एक स्लॉट मिळू शकतो; सिंगल-वेटर (SPSC/MPSC) रिसीव्ह एंडपॉइंट एका वेळी फक्त एका सिलेक्टरशी बाइंड होऊ शकतो; यापैकी कोणताही नियम मोडल्यास `SelectError::AlreadySelected` परत केला जातो आणि पूर्वीचे बाइंडिंग कायम राहते. मल्टी-वेटर (MPMC) रिसीव्ह एंडपॉइंट अनेक सिलेक्टर्सद्वारे शेअर केला जाऊ शकतो. सिलेक्टर कमाल `sel_state::SLOT_CAP` स्लॉट नोंदवू शकतो; त्यापेक्षा जास्त झाल्यास `add` हे `SelectError::Full` परत करते; नाकारलेल्या `add` मुळे रेडी बिटमॅप बदलत नाही आणि नोंदवण्याचा खर्च आधीच नोंदवलेल्या चॅनेल्सच्या संख्येवर अवलंबून नसतो.

Blocking wait साठी `try_select`, `select`, `select_timeout`; async wait साठी `select_async`, `select_with_timer`, `select_timeout_async` `rt` खाली timer wheel reuse करते. `SelectMode` चे `Rr`, `Rand`, `Bias` multiple channels simultaneously ready असताना scan order ठरवतात.

`SelectToken::slot_idx` slot index वाचतो, `recv` संबंधित receiver मधून message काढतो; token consume न होता drop झाल्यास reserved slot release होते.

`state` सिलेक्टर आणि प्रत्येक चॅनेलद्वारे शेअर केलेला `sel_state::SelState` परत करते; इतर थ्रेड्स त्याचा वापर प्रतीक्षा स्थिती पाहण्यासाठी (`is_waiting_sc`) करू शकतात, कारण सिलेक्टर स्वतः क्रॉस-थ्रेड नसतो.

अनेक रिसीव्हर प्रकार समान असल्यास `TypedSelect` वापरता येतो: तो सिग्नेचरमध्ये रिसीव्हर प्रकार निश्चित करतो आणि रनटाइममध्ये `SelectMode::Rr` वापरणारा `Select`च असतो; स्लॉट, बिटमॅप, समान-प्रकार स्कॅनिंग आणि जागृती प्रोटोकॉल पूर्णपणे समान राहतात. टाइप पॅरामीटर केवळ कंपाइल-टाइमवर विविध प्रकारचे रिसीव्हर नाकारतो. इंटरफेस `Select`सारखेच आहे: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` खाली `select_timeout_async`ही उपलब्ध आहे. `TypedToken::slot_idx` स्लॉट देतो आणि `recv(&R)` संदेश काढतो.

खालील demo `examples/typed_select.rs` शी संबंधित आहे:

```rust
//! समान प्रकारच्या चॅनेलवर प्रकार-निश्चित `TypedSelect` वापरण्याचे प्रदर्शन.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` homogeneous multi-stream multiplexer तयार करते, `bounded_tx`, `bounded_tx_with_weight` sender attach करून `MTx` परत देते. Blocking drain साठी `try_recv`, `recv`, `recv_timeout`; async drain साठी `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` खाली timer wheel reuse करते. प्रत्येक चॅनल प्रति round जास्तीत जास्त weight भरलेल्या messages drain होतात, `DEFAULT_WEIGHT` 128 आहे.

### One-shot चॅनल

`oneshot::channel()` हे `(OneshotTx, OneshotRx)` परत करते. सेंडरवरील `send(self, val)` केवळ एकदा कॉल करता येते; रिसीव्हर `try_recv`, `recv` आणि `recv_timeout` वापरून ब्लॉकिंग रीड करतो, किंवा थेट `Future` म्हणून वापरून `recv_with_timer` कॉल करून अॅसिंक्रोनसपणे वाट पाहू शकतो; `rt` सक्रिय केल्यानंतर `recv_timeout_async` आणि `bind_ui_wake` उपलब्ध होतात.

`OneshotPool::new(cap)` जास्तीत जास्त `cap` kernels cache ठेवते, `channel()` cache मधून घेते व पूर्ण झाल्यावर परत करते, त्यानंतरचे requests cached kernels prefer करते.

### Close broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` व receiver परत देतात.

`CloseHandle` क्लोन करता येते; `tx_cnt` उरलेल्या हँडल्सची संख्या परत करते, तर `close` सध्याचा हँडल स्पष्टपणे वापरून संपवतो; सेंडर हँडलचे `is_closed` सर्व रिसीव्ह एंडपॉइंट्स बाहेर गेले आहेत की नाही ते दर्शवते. शेवटचा हँडल रिलीज झाल्यावर रिसीव्ह एंडपॉइंटवरील `recv` क्लोज त्रुटीने परतते.

### Wait groups

`WaitGroup::new`, `with_data` आणि `with_threshold` वेट ग्रुप तयार करतात; `guard` पासून `WaitGuard` निर्माण होतो आणि त्याच्या डिस्ट्रक्टरमध्ये काउंट एकाने कमी होतो; `set_threshold` जागृतीची थ्रेशोल्ड डायनॅमिकपणे समायोजित करते; `cnt`, `is_ready`, `wait_timeout`, `wait_async` आणि `wait` चौकशी व वाट पाहण्यासाठी वापरले जातात; `rt` सक्रिय केल्यानंतर `bind_ui_wake` देखील उपलब्ध होते.

`InlineWaitGroup` const generic ने threshold देते, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` उपलब्ध, स्वतः struct मध्ये embed करता येते.

### Memory audit

`examples/mem_audit.rs` counting allocator install करते, प्रत्येक चॅनल प्रकारासाठी तीन exact heap allocation events print करते: construct नंतर, single message send नंतर, व drain नंतरही वाटलेले spare blocks.

```sh
cargo run -p hio_chan --example mem_audit
```

Inline portion वेगळा `size_of` ने print होते. Bounded rings व message blocks मध्ये heap portion प्रमुख, handles व lane arrays मध्ये inline portion प्रमुख.

### Unified operations व errors

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` generic code ला same-type endpoints एकत्रितपणे handle करण्यास मदत करतात.

Errors operation नुसार वेगळे: `TrySendErr` मध्ये `Full`, `Closed` variants; `SendErr` सर्व receivers closed असल्याचे दर्शवतो; `SendTimeoutErr` मध्ये `Timeout`, `Closed`; `TryRecvErr` मध्ये `Empty`, `Closed`; `RecvErr` सर्व senders closed असल्याचे दर्शवतो; `RecvTimeoutErr` मध्ये `Timeout`, `Closed`. Send failure errors `into_inner` वापरून message परत मिळवता येते.

## कामगिरी मूल्यमापन तपशील

${ ./bench/detail.md }
