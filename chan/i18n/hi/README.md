# hio_chan

hio का चैनल लाइब्रेरी: एक ही लॉक-मुक्त क्यू इन्वर्नमेंट ब्लॉकिंग एंडपॉइंट और असिंक्रोनस एंडपॉइंट दोनों प्रदान करता है।

चैनल निर्माण पर स्टैटिक फ्लेवर निर्धारित होता है, एंडपॉइंट शून्य-कॉपी विन्यू में परिवर्तित हो सकते हैं। सस्पेंड और वेकअप का वेट नोड फ्यूचर या कॉलर स्टैक फ्रेम पर स्थिर होता है, सामान्य भेजने-प्राप्ति में हीप मेमोरी आवंटित नहीं होती।

## प्रदर्शन परीक्षण

${ ./bench.md }

## मुख्य विशेषताएँ

- स्टैक-स्थिर वेट नोड: `SingleWait` चैनल कोर में इनलाइन होता है, `WaitNode` सीधे `RecvFut`, `SendFut` का फ़ील्ड है, असिंक्रोनस सस्पेंड और ब्लॉकिंग सस्पेंड एक ही स्टेट मशीन साझा करते हैं, वेट पाथ में बॉक्सिंग नहीं होती।
- स्टैटिक फ्लेवर: `spsc`, `mpsc`, `mpmc` कम्पाइल-टाइम पर क्यू इम्प्लीमेंटेशन, प्रोडक्शन व कन्ज़्यूप्शन बेसिटी और वेट रजिस्ट्री चुनते हैं; `Single` और `Multi` मार्क हैंडल को क्लोन और क्रॉस-थ्रेड शेयर करने की क्षमता दर्शाते हैं।
- ब्लॉकिंग और असिंक्रोनस एंडपॉइंट आपस में संचार करते हैं: चार निर्माण संयोजन ब्लॉकिंग भेज-प्राप्ति, असिंक्रोनस भेज-प्राप्ति और मिश्रित भेज-प्राप्ति कवर करते हैं; `into_async`, `into_blocking` कोर स्वामित्व सीधे स्थानांतरित करते हैं, डेटा प्रतिलिपि नहीं बनाते।
- एकल एटॉमिक रीड-राइइट की वन-शॉट चैनल: `oneshot` भेजने वाले और प्राप्तकर्ता की अपनी-अपनी एग्जिट फ्लैग से कोर स्वामित्व निर्धारित करता है, पूर्ण राउंड में प्राप्तकर्ता पर एटॉमिक ऑपरेशन नहीं होते; `OneshotPool` कोर पुनर्उपयोग करके पुनरावृत्ति आवंटन से बचाता है।
- बंद-प्रसार: `NullQueue` संदेश वाहक नहीं करता, केवल सभी संदेशक भेजने वाले बंद हो गए का प्रसार करता है; `CloseHandle` क्लोन करने योग्य है, अंतिम हैंडल मुक्त होने या स्पष्ट `close` पर प्राप्तकर्ता जागते हैं।
- संघनित वेट ग्रुप: `WaitGroup` वेट बिट, गार्ड संख्या और मालिक गिनती को एकल 64-बिट एटॉमिक शब्द में पैक करता है, `guard` और गार्ड विनाश प्रत्येक एक एटॉमिक अपडेट चलाते हैं; `InlineWaitGroup` सीधे इनबेड किया जा सकता है।
- रूटिंग प्राइमिटिव: `Select` बिटमैप के माध्यम से अधिकतम 64 चैनलों की आगमन घटनाओं को पंजीकृत करता है, सीमा पार होने पर आवश्यकतानुसार ओवरफ्लो वर्ड जोड़े जाता है, ब्लॉकिंग और असिंक वेटिंग का समर्थन करता है; जब सक्रिय स्लॉट समान प्रकार के हों तो पूरी राउंड स्कैन मोनोमॉर्फिक फलन के भीतर पूर्ण होती है। `TypedSelect` साइनचर में रिसीवर प्रकार को स्थिर करता है, रनटाइम पर `Select` की उसी राउंड-रोबिन रूटिंग का अनुसरण करता है, केवल प्रकार पैरामीटर के माध्यम से कम्पाइल-टाइम पर असमान प्रकार के रिसीवर को अस्वीकार करता है; `Multiplex` प्रति-चैनल वेट के आधार पर समांतर चैनलों को खाली करता है।
- सम-थ्रेड चैनल: `*_local_async` `!Send` एंडपॉइंट लौटता है, कम्पाइलर दोनों सिरों को उसी थ्रेड में रखने की गारंटी देता है, कोर इसीलिए सभी क्रॉस-कोर वेकअप बैरियर बंद कर देता है।
- प्लेटफ़ॉर्म और क्षमता के अनुसार जागृति प्रोटोकॉल चुनें: क्रॉस-थ्रेड एंडपॉइंट निर्माण पर `barrier::light_barrier_free()` और क्षमता के आधार पर प्रोटोकॉल तय किया जाता है; Linux पर त्वरित `membarrier` पंजीकृत है; Windows पर बड़ी क्षमता और असीमित एंडपॉइंट "हॉट-पाथ में शून्य हार्डवेयर बैरियर + स्टॉप-साइड पर एक बार प्रोसेस-लेवल रीफ़्रेश" वाला असममित प्रोटोकॉल अपनाते हैं; छोटी क्षमता (`cap <= ASYNC_SC_MAX_BOUND`, 256) और शेष प्लेटफ़ॉर्म पर सममित SC बना रहता है, देखें `shared::async_sc_bounded`।
- वैकल्पिक रनटाइम एकीकरण: `rt` सक्रिय करने पर, सम-कोर वेकअप 0-एटॉमिक LIFO कतार में जोड़ा जाता है, टाइमआउट 4KB टाइमर वील पुनर्उपयोग करता है, और 1Hz हुक से सेगमेंटेड क्यू की खाली ब्लॉक रीकावर की जाती हैं।

## फ़ीचर गेटिंग

- डिफ़ॉल्ट बिल्ड (खाली फ़ीचर): चैनल, ब्लॉकिंग और असिंक्रोनस एंडपॉइंट, रूटिंग, वेटिंग ग्रुप, वन-शॉट चैनल और क्लोज़ ब्रॉडकास्ट
- `rt` (डिफ़ॉल्ट नहीं): [hio_exec](https://docs.rs/hio_exec) को शामिल करता है; असिंक्रोनस एंडपॉइंट के लिए `send_timeout`, `recv_timeout` जोड़ता है, साथ ही `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` और UI जागृति गेट
- `spin-stats` (डिफ़ॉल्ट नहीं): थ्रेड-लोकल सिलेक्टर काउंटर (`spin_stat::Stats`, `take` और `record_*`) तथा `hio_queue/spin-stats` को फ़ॉरवर्ड करता है; रूटर थ्रेड के अनुसार स्लॉट प्रोबिंग की संख्या रिकॉर्ड करता है; डिफ़ॉल्ट बंद होने पर काउंटिंग ओवरहेड शून्य होता है

`rt` मॉड्यूल स्वयं `pub(crate)` है, बाहर प्रकट नहीं होता; सक्षम करने पर केवल crate रूट से `TrimSpare` निर्यातित होता है, UI जागृति गेट `ui_wake` मॉड्यूल और `ChanUiGate` के माध्यम से निर्यातित होता है।

असिंक्रोनस एंडपॉइंट `rt` पर निर्भर नहीं करते: `send`, `recv` शून्य-बॉक्सिंग फ्यूचर उत्पन्न करते हैं, `send_with_timer`, `recv_with_timer` किसी भी टाइमर फ्यूचर को स्वीकार करते हैं।

## फ़ाइल लेआउट

- `src/lib.rs`: मॉड्यूल घोषणाएँ, एंडपॉइंट और त्रुटि प्रकार री-एक्सपोर्ट, साथ में `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` यूनिफ़ॉर्म ट्रेट।
- `src/error.rs`: चैनल ऑपरेशन और टाइमआउट त्रुटि प्रकार।
- `src/block_tx.rs`: ब्लॉकिंग ट्रांसमिट एंड `Tx`, `MTx` और `WeakTx`।
- `src/block_rx.rs`: ब्लॉकिंग रिसीव एंड `Rx`, `MRx`, `WeakRx` और आइटरटर व्यू।
- `src/async_tx.rs`: असिंक्रोनस ट्रांसमिट एंड `AsyncTx`, `MAsyncTx` और शून्य-बॉक्सिंग ट्रांसमिट फ्यूचर `SendFut`।
- `src/async_rx.rs`: असिंक्रोनस रिसीव एंड `AsyncRx`, `MAsyncRx` और शून्य-बॉक्सिंग रिसीव फ्यूचर `RecvFut`।
- `src/local.rs`: सम-थ्रेड एंडपॉइंट `LocalTx`, `LocalRx` और `!Send` फ्यूचर `LocalSendFut`, `LocalRecvFut`।
- `src/spsc.rs`: एकल-प्रोड्यूसर एकल-कन्ज़्यूमर कंस्ट्रक्टर, साथ में `Ring`, `One`, `Seg` फ्लेवर एलियस।
- `src/mpsc.rs`: मल्टी-प्रोड्यूसर सिंगल-कंज़्यूमर कंस्ट्रक्टर, साथ ही `Ring`, `One`, `Seg`, `SegFifo`, `Null` टाइप एलियास।
- `src/mpmc.rs`: मल्टी-प्रोड्यूसर मल्टी-कंज़्यूमर कंस्ट्रक्टर, साथ ही `Ring`, `One`, `Seg`, `SegFifo`, `Null` टाइप एलियास।
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` स्टैटिक फ्लेवर विवरण।
- `src/shared.rs`: `ChanShared` कोर, 128-बाइट कैश लाइन से क्यू और कूल रेफ़रेंस काउंट को अलग रखा जाता है।
- `src/wait/`: प्रतीक्षा पंजीकरण-पुस्तिका `WaitReg`, ब्लॉकिंग नोड `BlockNode`, भविष्य में निश्चित किया जा सकने वाला असिंक नोड `WaitNode` और इनलाइन `SingleWait`।
- `src/wait_multi.rs`: मल्टी-वेटर रजिस्ट्री `MultiWait`।
- `src/select/`: `Select`, `SelectMode`, `SelectToken` और `SelectRx`, असिंक प्रवेश-द्वार और स्लॉट अभियोजन सहित।
- `src/typed.rs`: `Select` के समान-प्रकार टाइप शेल `TypedSelect` और `TypedToken`, जो प्रकार पैरामीटर के माध्यम से कम्पाइल-टाइम पर रिसीवर को स्थिर करते हैं।
- `src/sel_state.rs`: `Select` और `Multiplex` साझा लॉक-मुक्त अनुप्रण-निरंतरता बिटमैप और वेट अवस्था।
- `src/mux.rs`: भार-समूह खाली करने वाला `Multiplex`, `Mux` और `DEFAULT_WEIGHT`।
- `src/oneshot.rs`: वन-शॉट चैनल `OneshotTx`, `OneshotRx` और कोर पूल `OneshotPool`।
- `src/null.rs`: शून्य-बफ़र बंद-प्रसार क्यू `NullQueue` और `CloseHandle`।
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` और `WaitGuard`।
- `src/stream.rs`: टाइमर रेस सहायक और पुनर्उपयोग योग्य `AsyncStream`, `AsyncSink` पोलिंग अवस्था।
- `src/rt.rs`: `rt` विशेषता के तहत निजी मॉड्यूल, जो `TrimSpare` और रिक्त ब्लॉक रिक्लेम हुक प्रदान करता है; केवल crate रूट से `TrimSpare` निर्यातित होता है।
- `src/ui_wake.rs`: `rt` फ़ीचर के तहत एक-तरफ़ा एज UI वेक-अप गेट `ChanUiGate`, जो [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) के `SleepGate` का पुनः-उपयोग करता है।
- `src/spin_stat.rs`: `spin-stats` फ़ीचर के तहत थ्रेड-लोकल सिलेक्टर काउंटिंग मॉड्यूल (`Stats`, `take` और `record_*`)।
- `examples/basic.rs`: ब्लॉकिंग मार्ग-चयन और ब्लॉकिंग-से-असिंक्रोनस का पूर्ण डेमो।
- `examples/typed_select.rs`: समान-प्रकार चैनल `TypedSelect` का ब्लॉकिंग मार्ग-चयन डेमो।
- `examples/mem_audit.rs`: रिक्त चैनल की निवास मेमोरी मापता है, निर्माण, एकल भेजने और खाली करने के बाद तीन आइटम में आवंटन घटनाएँ रिपोर्ट करता है।

## उपयोग और इंटरफ़ेस

निम्न पूर्ण उदाहरण `examples/basic.rs` से मेल खाता है:

```rust
//! ब्लॉकिंग और असिंक्रोनस मिश्र hio_chan, Select मार्ग-चयन और rt टाइमआउट का डेमो।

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
  // 1. ब्लॉकिंग MPSC और क्रॉस-ओएस-थ्रेड मल्टी-चैनल Select।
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

  // 2. ब्लॉकिंग प्रोड्यूसर -> असिंक्रोनस hio_exec रिसीवर, 4KB टाइमर वील टाइमआउट के साथ।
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

डेमो दो पंक्तियाँ प्रदर्शित करता है: `blocking select received: ["alpha", "beta"]` (क्रम दो प्रोड्यूसर थ्रेडों की प्रक्रियाक्रम पर निर्भर) और `hybrid async value: 42`। दूसरा भाग `rt` फ़ीचर सक्रिय करने की आवश्यकता रखता है।

### कंस्ट्रक्टर

`hio_chan::spsc`, `mpsc`, `mpmc` प्रत्येक निम्न फंक्शन निर्यात करते हैं:

- `bounded_block(cap)`: सीमित रिंग, ब्लॉकिंग ट्रांसमिट एंड और ब्लॉकिंग रिसीव एंड।
- `bounded_async(cap)`: सीमित रिंग, असिंक्रोनस ट्रांसमिट एंड और असिंक्रोनस रिसीव एंड।
- `bounded_block_async(cap)`: सीमित रिंग, ब्लॉकिंग ट्रांसमिट एंड और असिंक्रोनस रिसीव एंड।
- `bounded_async_block(cap)`: सीमित रिंग, असिंक्रोनस ट्रांसमिट एंड और ब्लॉकिंग रिसीव एंड।
- `one_block()`, `one_async()`: क्षमता 1 का हैनडओवर क्यू।
- `unbounded_block()`, `unbounded_async()`: असीम सेगमेंटेड क्यू।
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: असीम सेगमेंटेड क्यू का ग्लोबल फर्स्ट-इन-फर्स्ट-आउट विरूप (`SegFifo`), टिकेट नंबर द्वारा सभी प्रोड्यूसर के बीच, तथा हैंडल क्रॉस-थ्रेड स्थानांतरण के बाद भी प्राप्तक क्रम की गारंटी, कीमत सभी प्रोड्यूसर एक टिकेट लाइन साझा करते हैं। `mpmc` और `mpsc` दोनों प्रदान करते हैं।
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` और `mpsc` के सम-थ्रेड चैनल, `LocalTx` और `LocalRx` लौटाते हैं।
- `mpsc` और `mpmc` में अतिरिक्त `null_block()`, `null_async()`: बंद-प्रसार चैनल, `CloseHandle` और रिसीवर एंड लौटाते हैं।
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` और `new::<F, S, R>()`: कस्टम `Flavor` से एंडपॉइंट निर्माण; `build_sc` दोनों सिरोटों पर जागृति प्रोटोकॉल को बंधनाकारी बनाता है।

कंसट्रक्टर एंडपॉइंट जोड़ी के एलियास लौटते हैं: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` और `AsyncBlockPair<F>`; `spsc` और `mpsc` में सम-थ्रेड `LocalPair<F>` भी उपलब्ध है।

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` और `mpsc::unbounded_local_async()` का `Seg` प्रोड्यूसर थ्रेड के अनुसार लेन-विभाजित असीम क्यू है: समान प्रोड्यूसर थ्रेड में भेजना कड़ा FIF, विभिन्न प्रोड्यूसर के बीच क्रम गारंटी नहीं है। लेन-विभाजन थ्रेड पर आधारित है, ट्रांसमिट हैंडल पर नहीं, इसलिए एक `MTx`, `MAsyncTx` हैंडल को दूसरे थ्रेड में ले जाने पर, उस हैंडल का अपना पिछला संदेश नए थ्रेड से भेजे गए संदेशों के बाद प्राप्त हो सकता है। क्रॉस-थ्रेड स्थानांतरण के बाद भी एकल-हैंडल क्रम बनाए रखने के लिए, उस हैंडल को एक थ्रेड पर स्थिर रखकर भेजें, या स्वयं भेजने का समन्वय करें।

ग्लोबल क्रम आवश्यक होने पर `mpsc::unbounded_block_fifo()` या `mpsc::unbounded_async_fifo()` (`SegFifo`) का उपयोग करें: यह एकल टिकेट चेन रखता है, रिसीवर सभी प्रोड्यूसर के संदेशों को भेजने के क्रम में देखते हैं, हैंडल क्रॉस-थ्रेड स्थानांतरण पर भी क्रम विक्षोभ नहीं होता; कीमत सभी प्रोड्यूसर प्रति-संदेश एक ही टिकेट कैश लाइन के लिए प्रतिस्पर्धा करते हैं, थ्रूपुट प्रोड्यूसर संख्या के साथ घटता है। थ्रूपुट प्राथमिकता और केवल एकल-थ्रेड क्रम पर निर्भरता होने पर डिफ़ॉल्ट `Seg` का उपयोग करें।

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` का `Seg` भी प्रोड्यूसर थ्रेड के अनुसार लेन-विभाजित है: 16 स्वतंत्र `MpmcSeg` लेन प्रत्येक कई प्रोड्यूसर और कई कन्ज़्यूमर हैंडल करती हैं, कन्ज़्यूमर लेनों के बीच राउंड-रॉबिन स्वीप करते हैं। समान प्रोड्यूसर थ्रेड में FIF, विभिन्न प्रोड्यूसर के बीच क्रमरहित; हैंडल क्रॉस-थ्रेड स्थानांतरण का प्रभाव `mpsc` के समान है। एकल-हैंडल क्रॉस-थ्रेड क्रम या ग्लोबल टिकेट क्रम आवश्यक होने पर `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) का उपयोग करें, यह एकल `tail`/`head` चेन पर लौटता है, कीमत सभी थ्रेड एक ही टिकेट लाइन के लिए प्रतिस्पर्धा करते हैं।

दोनों डिफ़ॉल्ट `Seg` की 16 लेन आवश्यकता पर स्थापित होती हैं, प्रत्येक केवल 1 / 2 स्पेयर ब्लॉक कैश करती है, रिक्त चैनल निवास लगभग 1.2 KB (MPSC) और 0.9 KB (MPMC), एकल-लेन `SegFifo` लगभग 2.0 KB और 1.4 KB (`u64` चार्ज)। अविनीत लेन संदेश ब्लॉक नहीं आवंटित करतीं, प्रत्येक प्रोड्यूसर लेन प्रथम भेज पर ही शेल्फ़ स्थापित करती है और प्रथम ब्लॉक आवंटित करती है (`u64` में शेल्फ़ 512 बाइट, ब्लॉक 2072 / 1024 बाइट); कन्ज़्यूमर `used` बिटमैप से स्वीप करता है, एकल प्रोड्यूसर उच्च-नंबर लेन में हो भी तो केवल एक लेन प्रोब होती है। अधिक चैनल, कम भेजने वाले थ्रेड होने पर `Ring` या `SegFifo` को प्राथमिकता दें।

### ब्लॉकिंग एंडपॉइंट

`Tx`, `MTx` में `try_send`, `send`, `send_timeout`, `send_batch` और `send_batch_vec` उपलब्ध हैं; `Rx`, `MRx` में `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` उपलब्ध हैं।

दोनों सिरों में `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` अवस्था-पूछताछ, `into_async` असिंक्रोनस एंडपॉइंट में परिवर्तन। `MTx`, `MRx` का `downgrade` `WeakTx`, `WeakRx` देता है, वीक हैंडल चैनल आयु विस्तार नहीं करते।

### असिंक्रोनस एंडपॉइंट

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` में `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, तथा `send_with_timer`, `recv_with_timer` उपलब्ध हैं। `rt` सक्षम करने पर अतिरिक्त रूप से `send_timeout`, `recv_timeout`, `bind_ui_wake` और `register_reclaim` उपलब्ध हैं। `MAsyncTx`, `MAsyncRx` का `downgrade` `WeakAsyncTx`, `WeakAsyncRx` देता है; दुर्बल हैंडल चैनल की आयु नहीं बढ़ाते।

`AsyncTx`, `AsyncRx` एकल-प्रतीक्षा-स्लॉट रजिस्ट्री का उपयोग करते हैं; `send`, `recv` और उनके टाइमिंग वेरिएंट `&mut self` का विशेष (exclusive) उपयोग करते हैं, इसलिए एक ही एंडपॉइंट पर केवल एक पेंडिंग future हो सकता है; `MAsyncTx`, `MAsyncRx` बहु-प्रतीक्षु रजिस्ट्री का उपयोग करते हैं, फिर भी `&self` रहते हैं, समानांतर प्रतीक्षा संभव है।

`AsyncStream`, `AsyncSink` निर्माण समय पर क्रमशः `AsyncRx`, `AsyncTx` का विशेष (exclusive) उपयोग करते हैं (`new(&mut rx)`, `new(&mut tx)`), क्रॉस-पोल future स्थिति को सहेजते हैं, select लूप में बार-बार प्राप्त/भेज के लिए।

### सम-थ्रेड चैनल

दोनों सिरों एक ही थ्रेड में उपयोग होने पर, वेकअप प्रोटोकॉल का बैरियर केवल लागत है। `spsc::bounded_local_async`, `mpsc::bounded_local_async` आदि कंस्ट्रक्टर `LocalTx`, `LocalRx` लौटाते हैं, जिनका `PhantomData<Rc<()>>` एंडपॉइंट और `send`, `recv` द्वारा उत्पन्न फ्यूचर को `!Send` बना देता है, कम्पाइलर क्रॉस-थ्रेड स्थानांतरण अस्वीकार करता है, कोर इसीलिए `sc_fence`, `light_barrier` और पार्किंग-किनारा बैरियर छोड़ देता है।

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// समान थ्रेड में सीधे नॉन-ब्लॉकिंग भेज-प्राप्ति संभव, पर्यायी क्रिया में कभी सस्पेंड नहीं होता।
tx.try_send(1).expect("स्थान उपलब्ध है");
assert_eq!(rx.try_recv().expect("क्यू में प्रवेश पूर्ण"), 1);

// रिंग भरने पर send फ्यूचर वेकअप पंजीकृत करता है, सम-थ्रेड विपक्षी द्वारा डीक्विड का प्रतीक्षा करता है।
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` प्रदान करता है `try_send`, `send`, `try_send_batch` और अवस्था-पूछताछ, `LocalRx` प्रदान करता है `try_recv`, `recv`, `try_recv_batch` और अवस्था-पूछताछ। `mpsc` का `LocalTx` सम-थ्रेड में `clone` कर सकते हैं, `spsc` का क्लोन करने योग्य नहीं।

सम-थ्रेड एंडपॉइंट ब्लॉकिंग भेज-प्राप्ति, `into_blocking`, वीक हैंडल, `Select` पंजीकरण और `register_reclaim` नहीं प्रदान करते: ये इंटरफ़ेस कोर को दूसरे थ्रेड को सौंपेंगे या क्रॉस-थ्रेड सीमा लाने में आएँगे, बैरियर-मुक्त पूर्वशर्त के विरुद्ध।

### वेकअप प्रोटोकॉल

क्रॉस-थ्रेड एंडपॉइंट्स के लिए दो बंद Dekker किनारों (edges) के रास्ते हैं; निर्माण समय पर प्लेटफ़ॉर्म और क्षमता के आधार पर एक का चयन होता है (`shared::async_sc` / `shared::async_sc_bounded`; ब्लॉकिंग और एसिंक्रोनस एंडपॉइंट्स एक ही नियम का पालन करते हैं, केवल मिश्रित निर्माण में ब्लॉकिंग पक्ष को असममित वाले पर स्थिर किया जाता है):

- असममित: गर्म पाथ पर प्रोड्यूसर केवल `light_barrier` चलाता है, Linux पर `MEMBARRIER_CMD_PRIVATE_EXPEDITED` पंजीकृत (या Windows) होने पर यह `compiler_fence` होता है, अर्थात प्रति-संदेश शून्य हार्डवेयर बैरियर; पार्किंग साइड एक प्रक्रिया-स्तर `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) चुकाता है।
- सममित SC: दोनों सिरों प्रकाशन और प्रोब के बीच एक-एक `fence(SeqCst)` चलाते हैं, प्रति-संदेश लगभग 7.5 ns, परंतु पार्किंग में प्रक्रिया-स्तर रीफ़्रेश की आवश्यकता नहीं।

असममित प्रोटोकॉल प्रत्येक संदेश में दो बैरियर बचाता है; लागत केवल वास्तविक पार्किंग के समय ही होती है। पार्किंग दर कम होने पर यह तेज़ होता है (थ्रूपुट दृश्यों में −25% −44%), परंतु पार्किंग सघन होने पर 1.5–1.6 गुना पीछे रह जाता है (क्षमता 1 का पिंग-पोंग स्वरूप)। अतः बाउंडेड एंडपॉइंट की पूर्वनिर्धारित मान: `cap <= ASYNC_SC_MAX_BOUND` (256) SC से गुज़रती है, `cap > 256` और अनबाउंडेड एंडपॉइंट प्लेटफ़ॉर्म की पूर्वनिर्धारित असममित प्रोटोकॉल से गुज़रती है; `Multiplex` प्रत्येक स्ट्रीम अपनी क्षमता के अनुसार साइड चुनती है। `chan/rt_*_park` दृश्यों में `_asym` तुलनात्मक लाइनें हैं, `chan/rt_*_b100` दृश्यों में `_sc` तुलनात्मक लाइनें हैं, `./tool/benchGuard.js` उनके मीडियन अनुपात से इस नियम के दोनों सिरों की रक्षा करता है।

### मार्ग-चयन

`Select::new(mode)` सेलेक्टर बनाता है; `add` `Result<usize, SelectError>` लौटाता है, सफलता पर स्लॉट नंबर सहित; `remove` पंजीकरण रद्द करता है, `active_cnt` पंजीकृत चैनलों की गिनती करता है। एक ही रिसीविंग एंडपॉइंट सेलेक्टर में अधिकतम एक स्लॉट ले सकता है; एकल-प्रतीक्षु (SPSC/MPSC) रिसीविंग एंडपॉइंट एक समय में केवल एक सेलेक्टर से बाइंड हो सकता है; इनमें से किसी भी बाधा का उल्लंघन होने पर `SelectError::AlreadySelected` लौटाया जाता है, मौजूदा बाइंडिंग अपरिवर्तित रहती है। बहु-प्रतीक्षु (MPMC) रिसीविंग एंडपॉइंट्स को कई सेलेक्टर्स साझा कर सकते हैं। सेलेक्टर अधिकतम `sel_state::SLOT_CAP` स्लॉट पंजीकृत कर सकता है; सीमा पार होने पर `add` `SelectError::Full` लौटाता है; अस्वीकृत `add` रेडी बिटमैप को नहीं बदलता, पंजीकरण लागत पहले से पंजीकृत चैनलों की संख्या से स्वतंत्र होती है।

ब्लॉकिंग वेट `try_select`, `select`, `select_timeout` उपयोग करता है; असिंक्रोनस वेट `select_async`, `select_with_timer` उपयोग करता है, `select_timeout_async` `rt` में टाइमर वील पुनर्उपयोग करता है। `SelectMode` का `Rr`, `Rand`, `Bias` बहु-चैनल एकसाथ तैयार होने पर स्वीप क्रम तय करता है।

`SelectToken::slot_idx` स्लॉट संख्या पढ़ता है, `recv` संगत रिसीवर एंड से संदेश निकालता है; टोकन अपगृहीत रहते विनाश पर पूर्वाधारित स्लॉट मुक्त होता है।

`state` सेलेक्टर और प्रत्येक चैनल द्वारा साझा `sel_state::SelState` लौटाता है; अन्य थ्रेड इसका उपयोग प्रतीक्षा-अवस्था का निरीक्षण (`is_waiting_sc`) के लिए कर सकते हैं, क्योंकि सेलेक्टर स्वयं क्रॉस-थ्रेड नहीं होता।

कई रिसीवर के प्रकार समान हों तो `TypedSelect` का उपयोग कर सकते हैं: यह साइगनेचर में रिसीवर प्रकार को स्थिर करता है; रनटाइम पर `SelectMode::Rr` वाला `Select` ही चलता है; स्लॉट, बिटमैप, सम-प्रकार स्कैन और जागृति प्रोटोकॉल पूर्णतः एक जैसे रहते हैं; टाइप पैरामीटर केवल कंपाइल-टाइम पर भिन्न-प्रकार रिसीवर को अस्वीकार करता है। इंटरफ़ेस `Select` के समान है: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` में अतिरिक्त `select_timeout_async` भी है। `TypedToken::slot_idx` स्लॉट देता है, `recv(&R)` संदेश निकालता है।

निम्न डेमो `examples/typed_select.rs` से मेल खाता है:

```rust
//! समान-प्रकार के चैनलों पर टाइप-निर्धारित `TypedSelect` का उपयोग करने का प्रदर्शन।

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

`Multiplex::new()` समरूप बहु-स्ट्रीम मल्टीप्लेक्सर निर्मित करता है, `bounded_tx`, `bounded_tx_with_weight` ट्रांसमिट एंड जोड़ते हैं और `MTx` लौटाते हैं। ब्लॉकिंग खाली `try_recv`, `recv`, `recv_timeout` उपयोग करते हैं, असिंक्रोनस खाली `recv_async`, `recv_with_timer` उपयोग करते हैं, `recv_timeout_async` `rt` में टाइमर वील पुनर्उपयोग करता है। प्रत्येक चैनल प्रति-चक्र अधिकतम भार संख्या संदेश खाली करता है, `DEFAULT_WEIGHT` 128 है।

### वन-शॉट चैनल

`oneshot::channel()` से `(OneshotTx, OneshotRx)` लौटता है। सेंडर का `send(self, val)` केवल एक बार कॉल किया जा सकता है; रिसीवर `try_recv`, `recv`, `recv_timeout` से ब्लॉकिंग रीड करता है, या सीधे `Future` के रूप में उपयोग कर सकता है तथा `recv_with_timer` कॉल कर असिंक्रोनस रूप से प्रतीक्षा कर सकता है; `rt` सक्षम होने पर `recv_timeout_async` और `bind_ui_wake` उपलब्ध होते हैं।

`OneshotPool::new(cap)` अधिकतम `cap` कोर कैश करता है, `channel()` निकालता है और पूर्ण होने पर लौटाता है, पश्चात्तव विन्यास कैश कोर पुनर्उपयोग प्राथमिकता देते हैं।

### बंद-प्रसार

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` और रिसीवर एंड लौटाते हैं।

`CloseHandle` क्लोनयोग्य है; `tx_cnt` शेष हैंडल संख्या लौटाता है; `close` वर्तमान हैंडल को स्पष्ट रूप से खपत करता है; सेंडिंग हैंडल का `is_closed` यह सूचित करता है कि सभी रिसीविंग एंडपॉइंट्स छोड़ चुके हैं या नहीं। अंतिम हैंडल के मुक्त होने पर, रिसीविंग एंडपॉइंट का `recv` क्लोज़्ड एरर लौटाता है।

### वेट ग्रुप

`WaitGroup::new`, `with_data`, `with_threshold` से वेटिंग ग्रुप बनते हैं; `guard` से `WaitGuard` उत्पन्न होता है, गार्ड के डिस्ट्रक्शन पर काउंट एक घटता है; `set_threshold` जागृति थ्रेशोल्ड को गतिशील रूप से समायोजित करता है; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` से पूछताछ और प्रतीक्षा होती है; `rt` सक्षम होने पर अतिरिक्त `bind_ui_wake` भी उपलब्ध है।

`InlineWaitGroup` स्थिरांक जनरिक से थ्रेशोल्ड देता है, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` प्रदान करता है, स्वयं संरचना में इनबेड हो सकता है।

### मेमोरी मापन

`examples/mem_audit.rs` गणना-वितरक स्थापित करता है, प्रत्येक चैनल प्रकार के लिए तीन सटीक हीप-आवंटन घटनाएँ प्रिंट करता है: निर्माण के बाद, एकल संदेश भेजने के बाद, और खाली करने के बाद अभी भी धारित स्पेयर ब्लॉक।

```sh
cargo run -p hio_chan --example mem_audit
```

इनलाइन भाग `size_of` से अलग प्रिंट किया जाता है। सीमित रिंग और संदेश ब्लॉक मुख्यतः हीप भाग हैं, हैंडल और लेन-विभाजित लेन एरे मुख्यतः इनलाइन भाग हैं।

### यूनिफ़ॉर्म ऑपरेशन और त्रुटि

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` जनरिक कोड को समान प्रकार के एंडपॉइंट एकसमान रूप से संभालने देते हैं।

त्रुटियाँ ऑपरेशन के अनुसार विभाजित हैं: `TrySendErr` में `Full`, `Closed` होते हैं, `SendErr` रिसीवर एंड सभी बंद होने दर्शाता है, `SendTimeoutErr` में `Timeout`, `Closed` होते हैं, `TryRecvErr` में `Empty`, `Closed` होते हैं, `RecvErr` ट्रांसमिट एंड सभी बंद होने दर्शाता है, `RecvTimeoutErr` में `Timeout`, `Closed` होते हैं। भेज विफलता की त्रुटियाँ सभी `into_inner` द्वारा संदेश वापस प्राप्त की जा सकती हैं।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }
