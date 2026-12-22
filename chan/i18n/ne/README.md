# hio_chan

hio को च्यानल लाइब्रेरी: एउटै लक-मुक्त क्यु कर्नलले ब्लकिङ एण्डपवाइट र एसिन्क्रोनस एण्डपवाइट दुवै एकैसाथ प्रदान गर्छ।

च्यानल सिर्जना गर्दा स्थिर किसम निर्धारण हुन्छ, एण्डपवाइट शून्य-कॉपीमा पुनर्निर्देशन गर्न सकिन्छ। सस्पेन्ड र वेकअपका प्रतीक्षा नोडहरू फ्युचर वा कलर स्ट्याक फ्रेममा स्थिर हुन्छन्, सामान्य प्रसारण-ग्राहकले हिप मेमोरी आवंटन गर्दैन।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मूल विशेषताहरू

- स्ट्याक-स्थिर प्रतीक्षा नोड: `SingleWait` च्यानल कर्नलमा इनलाइन छ, `WaitNode` सिधै `RecvFut`, `SendFut` को फिल्डको रूपमा हुन्छ, एसिन्क्रोनस सस्पेन्ड र ब्लकिङ सस्पेन्डले एउटै स्टेट मसिन साझा गर्छन्, प्रतीक्षा पथले बक्सिङ गर्दैन।
- स्थिर किसम: `spsc`, `mpsc`, `mpmc` ले कम्पाइल-टाइममा क्यु अमलेमेन्सन, प्रोडक्सन र कन्सम्पसन कार्डिनलिटि र प्रतीक्षा रेजिस्ट्रि छनोट गर्छन्; `Single` र `Multi` ले ह्यान्डल क्लोन गर्न सकिन्छ कि क्रस-थ्रेड साझेदारी गर्न सकिन्छ भन्ने चिन्ह लगाउँछ।
- ब्लकिङ र एसिन्क्रोनस एण्डपवाइट आपसी: चार निर्माण संयोजनले ब्लकिङ प्रसारण/ग्राहक, एसिन्क्रोनस प्रसारण/ग्राहक र मिश्रित प्रसारण/ग्राहक कभर गर्छ; `into_async`, `into_blocking` ले कर्नल स्वामित्व सिधै हस्तान्तरण गर्छ, डेटा प्रतिलिपि गर्दैन।
- एकल एटामिक रिड-मोडाइ-राइट वान-साट च्यानल: `oneshot` ले पठाउने पक्ष र लिने पक्षको आफ्नै निरस्त सूचकले कर्नल स्वामित्व निर्धारण गर्छ, पूरा भइसकेको चरणमा लिने पक्षमा एटामिक सञ्चालन हुँदैन; `OneshotPool` ले कर्नल पुनर्वापत गरेर पुनरावृत्ति आवंटन जोगाउँछ।
- बन्द ब्रोडकास्ट: `NullQueue` ले सन्देश बोँदैन, सबै पठाउने पक्ष बन्द भइसकेको ब्रोडकास्ट मात्र गर्छ; `CloseHandle` क्लोन गर्न सकिन्छ, अन्तिम ह्यान्डल रिहा हुँदा वा स्पष्ट `close` मा लिने पक्षलाई वेकअप गरिन्छ।
- सघन प्रतीक्षा समूह: `WaitGroup` ले प्रतीक्षा बिट, गर्ड संख्या र स्वामी गणकलाई एउटा 64-बिट एटामिक शब्दमा प्याक गर्छ, `guard` र गर्ड डिस्ट्रक्टरले प्रत्येक एउटा एटामिक अपडेट गर्छ; `InlineWaitGroup` लाई सिधै इनलाइन गर्न सकिन्छ।
- रुटिङ प्रिमिटिभहरू: `Select` ले बिटम्याप प्रयोग गरी बढीमा 64 वटा च्यानलका आगमन घटनाहरू दर्ता गर्छ, त्यो सीमा नाघेपछि आवश्यकतानुसार ओभरफ्लो वर्ड जोड्छ, र ब्लकिङ तथा एसिन्क्रोनस प्रतीक्षा दुवै समर्थन गर्छ; सक्रिय स्लटहरू एउटै प्रकारका हुँदा पूरै राउन्डको स्क्यान मोनोमोर्फिक फङ्सनभित्रै सम्पन्न हुन्छ। `TypedSelect` ले सिग्नेचरमै रिसिभरको प्रकार निश्चित गर्छ, रनटाइममा `Select` को उही राउन्ड-रोबिन चयन प्रक्रिया प्रयोग गर्छ, र टाइप प्यारामिटर प्रयोग गरी कम्पाइल समयमा फरक प्रकारका रिसिभर मात्र अस्वीकार गर्छ; `Multiplex` ले प्रत्येक च्यानलको तौलअनुसार समरूप च्यानलहरू खाली गर्छ।
- सम-थ्रेड च्यानल: `*_local_async` ले `!Send` एण्डपवाइट फर्काउँछ, कम्पाइलरले दुवै सिमे सम-थ्रेडमा रहन्छ भन्ने ग्यारेन्टी दिन्छ, कर्नलले त्यसैले सबै क्रस-कोर वेकअप फेन्स बन्द गर्छ।
- प्लेटफर्म र क्षमताअनुसार जगाउने प्रोटोकल छान्नुहोस्: थ्रेड-पार एन्डपोइन्ट निर्माण गर्दा `barrier::light_barrier_free()` र क्षमताका आधारमा प्रोटोकल निर्धारण गरिन्छ, Linux मा त्वरित `membarrier` दर्ता गरिएको छ, Windows मा ठूलो क्षमता र असीमित एन्डपोइन्टहरू "हट पाथ जीरो-हार्डवेयर फेन्स + स्टे-साइड एक पटक प्रोसेस-स्तरीय रिफ्रेस" वाला असममित प्रोटोकल प्रयोग गर्छन्, सानो क्षमता (`cap <= ASYNC_SC_MAX_BOUND`, 256) र अन्य प्लेटफर्महरूमा सममित SC कायम रहन्छ, `shared::async_sc_bounded` हेर्नुहोस्।
- वैकल्पिक रनटाइम इन्टिग्रेसन: `rt` सञ्चालन गर्दा, सम-कोर वेकअप 0 एटामिक LIFO क्युमा जान्छ, टाइमआउट 4KB टाइमर वुल पुनर्वापत गर्छ, र 1Hz हुकले सेगमेन्टेड क्युका खाली ब्लक रिक्लेम गर्छ।

## फिचर गेटिङ

- डिफल्ट बिल्ड (खाली सुविधाहरू): च्यानल, ब्लकिङ र एसिङ्क एन्डपोइन्ट, रूटिङ, वेटिङ समूह, वन-टाइम च्यानल र क्लोज ब्रोडकास्ट
- `rt` (डिफल्ट बाहिर): [hio_exec](https://docs.rs/hio_exec) थपिएको छ; एसिङ्क एन्डपोइन्टका लागि `send_timeout`, `recv_timeout`, साथै `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` र UI वेक-गेट थपिएका छन्
- `spin-stats` (डिफल्ट बाहिर): थ्रेड-लोकल सिलेक्टर काउन्टर (`spin_stat::Stats`, `take` र `record_*`) र `hio_queue/spin-stats` फर्वार्डिङ, रूटरले थ्रेडअनुसार स्लट अन्वेषण सङ्ख्या रेकर्ड गर्छ; डिफल्ट रूपमा बन्द हुँदा गणनाको खर्च शून्य हुन्छ

`rt` मड्यूल आफै `pub(crate)` हुन्छ, बाहिर खुलाएँदैन; सक्रिय गर्पछ crate root बाट मात्र `TrimSpare` निर्यात हुन्छ, UI wake gate ले `ui_wake` मड्यूल र `ChanUiGate` मार्फत निर्यात हुन्छ।

एसिन्क्रोनस एण्डपवाइट `rt` मा निर्भर गर्दैन: `send`, `recv` ले शून्य-बक्सिङ फ्युचर उत्पादन गर्छ, `send_with_timer`, `recv_with_timer` ले कुनै पनि टाइमर फ्युचर स्वीकार गर्छ।

## फाइल लेआउट

- `src/lib.rs`: मोडुल घोषणा, एण्डपवाइट र त्रुटि प्रकार पुनः-निर्यात्, साथै `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` एकिकृत ट्रेट।
- `src/error.rs`: च्यानल सञ्चालन र टाइमआउट त्रुटि प्रकार।
- `src/block_tx.rs`: ब्लकिङ सेन्डर `Tx`, `MTx` र `WeakTx`।
- `src/block_rx.rs`: ब्लकिङ रिसेभर `Rx`, `MRx`, `WeakRx` र इटेरेटर व्यू।
- `src/async_tx.rs`: एसिन्क्रोनस सेन्डर `AsyncTx`, `MAsyncTx` र शून्य-बक्सिङ सेन्ड फ्युचर `SendFut`।
- `src/async_rx.rs`: एसिन्क्रोनस रिसेभर `AsyncRx`, `MAsyncRx` र शून्य-बक्सिङ रिसेभ फ्युचर `RecvFut`।
- `src/local.rs`: सम-थ्रेड एण्डपवाइट `LocalTx`, `LocalRx` र `!Send` फ्युचर `LocalSendFut`, `LocalRecvFut`।
- `src/spsc.rs`: एक-उत्पादक एक-उपभोक्ता कन्स्ट्रक्टर, साथै `Ring`, `One`, `Seg` किसम एलियस।
- `src/mpsc.rs`: मल्टि-प्रोड्युसर सिङ्गल-कन्ज्युमर कन्स्ट्रक्टर, साथै `Ring`, `One`, `Seg`, `SegFifo`, `Null` प्रकारका एलियासहरू।
- `src/mpmc.rs`: मल्टि-प्रोड्युसर मल्टि-कन्ज्युमर कन्स्ट्रक्टर, साथै `Ring`, `One`, `Seg`, `SegFifo`, `Null` प्रकारका एलियासहरू।
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` स्थिर किसम परिभाषा।
- `src/shared.rs`: `ChanShared` कर्नल, 128-बाइट क्याश लाइनले क्यु र ठण्डा रेफरेन्स गणक छुट्याउँछ।
- `src/wait/`: प्रतीक्षा रेजिस्ट्री `WaitReg`, ब्लकिङ नोड `BlockNode`, भविष्यमा फिक्स गर्न सकिने एसाङक नोड `WaitNode` र इनलाइन `SingleWait`।
- `src/wait_multi.rs`: बहु-प्रतीक्षाकर्ता रेजिस्ट्रि `MultiWait`।
- `src/select/`: `Select`, `SelectMode`, `SelectToken` र `SelectRx`, एसाङक इनपुट र स्लट कार्यान्वयनसहित।
- `src/typed.rs`: `Select` का समान-प्रकारका टाइप शेल `TypedSelect` र `TypedToken` हुन्, जसले टाइप प्यारामिटर प्रयोग गरी कम्पाइल समयमा रिसिभरको प्रकार निश्चित गर्छन्।
- `src/sel_state.rs`: `Select` र `Multiplex` ले साझा गर्ने लक-मुक्त अराइभल बिटम्याप र प्रतीक्षा अवस्था।
- `src/mux.rs`: वजन-आधारित ब्याच खाली गर्ने `Multiplex`, `Mux` र `DEFAULT_WEIGHT`।
- `src/oneshot.rs`: वान-साट च्यानल `OneshotTx`, `OneshotRx` र कर्नल पूल `OneshotPool`।
- `src/null.rs`: शून्य-बफर बन्द ब्रोडकास्ट क्यु `NullQueue` र `CloseHandle`।
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` र `WaitGuard`।
- `src/stream.rs`: टाइमर रेसिङ सहायक र पुनर्वापत योग्य `AsyncStream`, `AsyncSink` पोलिङ अवस्था।
- `src/rt.rs`: `rt` feature तहको निजी मड्यूल, `TrimSpare` र आइडल ब्लक क्लेम हुक प्रदान गर्दछ, crate root बाट मात्र `TrimSpare` निर्यात हुन्छ।
- `src/ui_wake.rs`: `rt` विशेषताअन्तर्गतको एकतर्फी UI वेकअप गेट `ChanUiGate`, जसले [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) को `SleepGate` पुनःप्रयोग गर्छ।
- `src/spin_stat.rs`: `spin-stats` सुविधाअन्तर्गतको थ्रेड-लोकल सिलेक्टर काउन्टिङ मोड्युल (`Stats`, `take` र `record_*`)।
- `examples/basic.rs`: ब्लकिङ राउटिङ र ब्लकिङ-देखि-एसिन्क्रोनस परिवर्तनको पूरा डेमो।
- `examples/typed_select.rs`: समान-किसम च्यानल `TypedSelect` को ब्लकिङ राउटिङ डेमो।
- `examples/mem_audit.rs`: खाली च्यानलको स्थायी मेमोरी गणना गर्छ, निर्माण, एक-पटक प्रसारण र खाली पारेपछि तीनवटा विभागमा आवंटन इभेन्ट रिपोर्ट गर्छ।

## प्रयोग र इन्टरफेस

तलको पूरा उदाहरण `examples/basic.rs` सँग मेल खान्छ:

```rust
//! ब्लकिङ र एसिन्क्रोनस मिश्रित hio_chan, Select राउटिङ र rt टाइमआउटको डेमो।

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
  // 1. ब्लकिङ MPSC र क्रस-ओएस-थ्रेड बहच्यानल Select।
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

  // 2. ब्लकिङ उत्पादक -> एसिन्क्रोनस hio_exec रिसेभर, 4KB टाइमर वुल टाइमआउटसहित।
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

डेमोले दुई पङ्क्ति आउटपुट गर्छ: `blocking select received: ["alpha", "beta"]` (क्रम दुई उत्पादक थ्रेडको अनुक्रममा निर्भर गर्छ) र `hybrid async value: 42`। दोस्रो भागमा `rt` फिचर सञ्चालन आवश्यक छ।

### कन्स्ट्रक्टर

`hio_chan::spsc`, `mpsc`, `mpmc` ले प्रत्येकले तलका फङ्सन निर्यात गर्छन्:

- `bounded_block(cap)`: बान्डेड रिङ, ब्लकिङ सेन्डर र ब्लकिङ रिसेभर।
- `bounded_async(cap)`: बान्डेड रिङ, एसिन्क्रोनस सेन्डर र एसिन्क्रोनस रिसेभर।
- `bounded_block_async(cap)`: बान्डेड रिङ, ब्लकिङ सेन्डर र एसिन्क्रोनस रिसेभर।
- `bounded_async_block(cap)`: बान्डेड रिङ, एसिन्क्रोनस सेन्डर र ब्लकिङ रिसेभर।
- `one_block()`, `one_async()`: क्षमता 1 को ह्यान्ड-ओभर क्यु।
- `unbounded_block()`, `unbounded_async()`: अनबान्डेड सेगमेन्टेड क्यु।
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: अनबान्डेड सेगमेन्टेड क्युको ग्लोबल FIFO भेरिएन्ट (`SegFifo`), टिकट नम्बरले सबै उत्पादकहरूमा र ह्यान्डल क्रस-थ्रेड सर्ने पछि पनि रिसेभ क्रम ग्यारेन्टी गर्छ, खर्च भनेकै बहु-उत्पादकहरूले एउटा टिकट-नम्बर लाइन साझा गर्छन्। `mpmc` र `mpsc` दुवैले प्रदान गर्छन्।
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` र `mpsc` को सम-थ्रेड च्यानल, `LocalTx` र `LocalRx` फर्काउँछ।
- `mpsc` र `mpmc` मा थप `null_block()`, `null_async()` छन्: बन्द ब्रोडकास्ट च्यानल, `CloseHandle` र रिसेभर फर्काउँछ।
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` र `new::<F, S, R>()`: कस्टम `Flavor` बाट एण्डप्वॉइन्ट बनाउन; `build_sc` ले दुवै तिरको wake protocol अनिवार्य गर्दछ।

कन्स्ट्रक्टरले एण्डप्वॉइन्ट जोडी एलियस फिर्ता गर्दछ: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` र `AsyncBlockPair<F>`; `spsc` र `mpsc` मा यस्तै एउटै थ्रेडको `LocalPair<F>` पनि छ।

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` र `mpsc::unbounded_local_async()` को `Seg` उत्पादक थ्रेड अनुसार लेन-बाँड अनबान्डेड क्यु हो: एउटै उत्पादक थ्रेडभित्रको प्रसारण कठोर FIFO हुन्छ, फरक उत्पादकहरूबीच क्रम ग्यारेन्टी हुँदैन। लेन-बाँडको आधार थ्रेड हो सेन्ड ह्यान्डल होइन, त्यसैले एउटा `MTx`, `MAsyncTx` ह्यान्डल अर्को थ्रेडमा सार्दा, त्यो ह्यान्डलले पहिले पठाएका सन्देशहरू नयाँ थ्रेडले पठाएका सन्देशहरू भन्दा पछि आउन सक्छन्। क्रस-थ्रेड सर्ने पछि पनि एउटा-ह्यान्डल क्रम कायम राख्न चाहिन्छ भने त्यो ह्यान्डल एउटै थ्रेडमा स्थिर गरी पठाउनुहोस्, वा स्वयं सेन्ड सिङक्रनाइज गर्नुहोस्।

ग्लोबल क्रम आवश्यक भए `mpsc::unbounded_block_fifo()` वा `mpsc::unbounded_async_fifo()` (`SegFifo`) प्रयोग गर्नुहोस्: यसले एकल टिकट-चेन राख्छ, रिसेभरले सबै उत्पादकहरूका सन्देशहरू प्रसारण क्रममा देख्छ, ह्यान्डल क्रस-थ्रेड सर्दा पनि क्रम बिग्रँदैन; खर्च भनेकै बहु-उत्पादकहरूले प्रत्येक सन्देश पठाउन एउटै टिकट-नम्बर क्याश लाइनको प्रतिस्पर्धा गर्छन्, थ्रुपुट उत्पादक संख्यासँगै घट्छ। थ्रुपुट प्राथमिकता र एउटै-थ्रेडभित्र मात्र क्रम निर्भरता भए डिफोल्ट `Seg` प्रयोग गर्नुहोस्।

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` को `Seg` समान रूपमा उत्पादक थ्रेड अनुसार लेन-बाँड छ: 16 वटा स्वतन्त्र `MpmcSeg` लेनहरूले प्रत्येकले बहु-उत्पादक र बहु-उपभोक्ता संसाधन गर्छन्, उपभोक्ताहरू लेनहरूबीच राउन्ड-रोबिन स्क्यान गर्छन्। एउटै उत्पादक थ्रेडभित्र FIFO, फरक उत्पादकहरूबीच क्रमरहित; ह्यान्डल क्रस-थ्रेड सर्ने असर `mpsc` जस्तै हुन्छ। एउटा-ह्यान्डल क्रस-थ्रेड क्रम वा ग्लोबल टिकट क्रम चाहिन्छ भने `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) प्रयोग गर्नुहोस्, यसले एकल `tail`/`head` चेनमा फर्कन्छ, खर्च भनेकै सबै थ्रेडले एउटै टिकट-नम्बर लाइनमा प्रतिस्पर्धा गर्छन्।

दुई डिफोल्ट `Seg` का 16 लेनहरू आवश्यक अनुसार स्थापना हुन्छन्, प्रत्येकले 1 / 2 रिर्जभ ब्लक मात्र केश गर्छ, खाली च्यानल स्थायी रूपमा लगभग 1.2 KB (MPSC) र 0.9 KB (MPMC) राख्छ, एकल-लेन `SegFifo` लगभग 2.0 KB र 1.4 KB (`u64` पेभरड)। प्रयोग नगरिएको लेनले सन्देश ब्लक आवंटन गर्दैन, प्रत्येक उत्पादक लेन पहिलो पटक पठाउदा मात्र सेलफ ढाँचा स्थापना र पहिलो ब्लक आवंटन गर्छ (`u64` मा सेलफ 512 बाइट, ब्लक 2072 / 1024 बाइट); उपभोक्ताले `used` बिटम्याप स्क्यान गर्छ, एउटा उत्पादक उच्च-नम्बर लेनमा पर्नपनि एउटा मात्र प्रोब् हुन्छ। च्यानल धेरै र सेन्ड थ्रेड कम भए प्राथमिकता `Ring` वा `SegFifo` मा दिनुहोस्।

### ब्लकिङ एण्डपवाइट

`Tx`, `MTx` ले `try_send`, `send`, `send_timeout`, `send_batch` र `send_batch_vec` प्रदान गर्दछ; `Rx`, `MRx` ले `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` प्रदान गर्दछ।

दुवै सिमेमा `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` अवस्था प्रश्न, `into_async` ले एसिन्क्रोनस एण्डपवाइटमा परिणत गर्छ। `MTx`, `MRx` को `downgrade` ले `WeakTx`, `WeakRx` दिन्छ, वीक ह्यान्डलले च्यानल आयु बढाउँदैन।

### एसिन्क्रोनस एण्डपवाइट

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ले `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, र `send_with_timer`, `recv_with_timer` प्रदान गर्दछ। `rt` सक्रिय गर्पछ अतिरिक्त `send_timeout`, `recv_timeout`, `bind_ui_wake` र `register_reclaim` उपलब्ध हुन्छ। `MAsyncTx`, `MAsyncRx` को `downgrade` ले `WeakAsyncTx`, `WeakAsyncRx` प्राप्त हुन्छ, कमजोर ह्यान्डलले च्यानलको आयु बढाउँदैन।

`AsyncTx` र `AsyncRx` ले एकल प्रतीक्षा-स्लट रजिस्ट्री प्रयोग गर्छन्; `send`, `recv` तथा तिनका टाइमिङ भेरियन्टहरूले `&mut self` को अनन्य उधार लिन्छन्, त्यसैले एउटै एन्डपोइन्टमा एउटा मात्र स्थगित future हुन सक्छ; `MAsyncTx` र `MAsyncRx` ले बहु-प्रतीक्षक रजिस्ट्री प्रयोग गर्छन्, तर अझै `&self` हुन्छन् र समानान्तर प्रतीक्षा गर्न सक्छन्।

`AsyncStream` र `AsyncSink` ले निर्माणका बेला क्रमशः `AsyncRx` र `AsyncTx` को अनन्य उधार लिन्छन् (`new(&mut rx)`, `new(&mut tx)`), र पोलिङका चक्रहरूबीचको future अवस्था सङ्रक्षण गरेर select लूपलाई पुनःपुनः पठन-प्राप्ति पोलिङ गर्न दिन्छन्।

### सम-थ्रेड च्यानल

दुवै सिमे एउटै थ्रेडमा प्रयोग हुँदा, वेकअप प्रोटोकलका फेन्सहरू खर्च मात्र हुन्छन्। `spsc::bounded_local_async`, `mpsc::bounded_local_async` जस्ता कन्स्ट्रक्टरले `LocalTx`, `LocalRx` फर्काउँछन्, जसको `PhantomData<Rc<()>>` ले एण्डपवाइट र `send`, `recv` ले उत्पादन गर्ने फ्युचर दुवै `!Send` हुन्छन्, कम्पाइलरले क्रस-थ्रेड सर्न अस्वीकार गर्छ, कर्नलले यसमा `sc_fence`, `light_barrier` र पार्क्-इज फेन्स छोड्छ।

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// एउटै थ्रेडभित्र सिधै नन-ब्लकिङ प्रसारण-ग्राहक गर्न सकिन्छ, पर्याएक्टिभ रूपमा गर्दा कहिल्यै सस्पेन्ड हुँदैन।
tx.try_send(1).expect("जाग छ");
assert_eq!(rx.try_recv().expect("क्युमा छ"), 1);

// रिङ पूरा हुँदा send फ्युचरले वेकअप दर्ता गर्छ, सम-थ्रेड परेले क्युबाट निकाल्दासम्म पर्खिन्छ।
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ले `try_send`, `send`, `try_send_batch` र अवस्था प्रश्न प्रदान गर्छ, `LocalRx` ले `try_recv`, `recv`, `try_recv_batch` र अवस्था प्रश्न प्रदान गर्छ। `mpsc` को `LocalTx` एउटै थ्रेडभित्र `clone` गर्न सकिन्छ, `spsc` को क्लोन गर्न सकिन्छैन।

सम-थ्रेड एण्डपवाइटले ब्लकिङ प्रसारण/ग्राहक, `into_blocking`, वीक ह्यान्डल, `Select` दर्ता र `register_reclaim` प्रदान गर्दैन: यी इन्टरफेसहरूले कर्नल अर्को थ्रेडलाई दिन्छन् वा क्रस-थ्रेड सिमाना परिचय गर्छन्, फेन्स-मुक्त अगामीसँग टक्कर हुन्छ।

### वेकअप प्रोटोकल

थ्रेडहरूबीचका एन्डपोइन्टहरूमा बन्द Dekker बाटाका दुई मार्ग छन्; निर्माणका बेला प्लेटफर्म र क्षमताअनुसार दुईमध्ये एउटा छानिन्छ (`shared::async_sc` / `shared::async_sc_bounded`; ब्लकिङ एन्डपोइन्ट र एसिङ्क्रोनस एन्डपोइन्टले एउटै नियम पालना गर्छन्, र मिश्रित निर्माणमा मात्र ब्लकिङ एन्डपोइन्टलाई असममित वाला निश्चित गरिन्छ):

- असममित: हट पथमा उत्पादकले मात्र `light_barrier` गर्छ, Linux ले `MEMBARRIER_CMD_PRIVATE_EXPEDITED` दर्ता गरेको (वा Windows) अवस्थामा यो `compiler_fence` हुन्छ, अर्थात् प्रत्येक सन्देशमा शून्य हार्डवेर फेन्स; पार्क् पक्षले एउटा प्रोसेस-लेभ `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) चुक्ता गर्छ।
- सममित SC: दुवै सिमेले प्रकाशन र प्रोब्बीच एउटा `fence(SeqCst)` गर्छन्, प्रत्येक सन्देशमा लगभग 7.5 ns, तर पार्कलाई प्रोसेस-लेभ रिफ्रेस चाहिँदैन।

असममित प्रविधिले प्रति सन्देशमा दुईवटा फेन्स बच्चाउँछ; त्यसको मूल्य केवल वास्तवमै पार्क हुँदा मात्र तिर्नुपर्ने हुन्छ। पार्किङ दर न्यून हुँदा यसले छिटो चल्ल्छ (थ्रूपुट परिदृश्य −25% −44%), तर पार्किङ घनिष्ट हुँदा उल्टो 1.5–1.6 गुण न्यून हुन्छ (क्षमता 1 को पिङ्ग्-पङ्ग् संरचना)। त्यसैले बान्डेड एन्डप्वइंटको मानिलो: `cap <= ASYNC_SC_MAX_BOUND` (256) हुँदा SC, `cap > 256` र अनबान्डेड एन्डप्वइंटको लागि प्ल्याटफर्मको मानिलो असममित प्रोटोकोल; `Multiplex` ले प्रत्येक स्ट्रिमले आफ्नै क्षमता अनुसार बाटो छान्छ। `chan/rt_*_park` परिदृश्यमा `_asym` तुलना पङ्क्ति, `chan/rt_*_b100` परिदृश्यमा `_sc` तुलना पङ्क्ति, `./tool/benchGuard.js` ले तिनको मध्यमा अनुपात प्रयोग गरेर यो नियमको दुवै छेउ रक्षा गर्छ।

### राउटिङ

`Select::new(mode)` ले चयनकर्ता सिर्जना गर्छ; `add` ले `Result<usize, SelectError>` फिर्ता गर्छ, सफल भए स्लट नम्बरसहित; `remove` ले पञ्जीकरण रद्द गर्छ र `active_cnt` ले पञ्जीकृत च्यानलहरूको सङ्ख्या गन्छ। एउटै प्राप्ति एन्डपोइन्ट चयनकर्तामा बढीमा एउटा स्लट ओगट्न सक्छ; एकल-प्रतीक्षक (SPSC/MPSC) प्राप्ति एन्डपोइन्टले एकै समयमा एउटा मात्र चयनकर्तासँग बाँधिन सक्छ; यीमध्ये कुनै पनि प्रतिबन्ध उल्लङ्घन भए `SelectError::AlreadySelected` फिर्ता गरिन्छ र पुरानो बाँधनी अपरिवर्तित रहन्छ। बहु-प्रतीक्षक (MPMC) प्राप्ति एन्डपोइन्टलाई धेरै चयनकर्ताहरूले साझा गर्न सक्छन्। चयनकर्ताले बढीमा `sel_state::SLOT_CAP` स्लट पञ्जीकरण गर्न सक्छ; सीमा नाघेमा `add` ले `SelectError::Full` फिर्ता गर्छ; अस्वीकृत `add` ले रेडी बिटम्यापलाई परिवर्तन गर्दैन, र पञ्जीकरणको लागत पहिलेबाट पञ्जीकृत च्यानलहरूको सङ्ख्यासँग सम्बन्धित हुँदैन।

ब्लकिङ प्रतीक्षा `try_select`, `select`, `select_timeout` प्रयोग गर्छ; एसिन्क्रोनस प्रतीक्षा `select_async`, `select_with_timer` प्रयोग गर्छ, `select_timeout_async` `rt` मा टाइमर वुल पुनर्वापत गर्छ। `SelectMode` को `Rr`, `Rand`, `Bias` ले बहच्यानल एकैपटक तयार हुँदा स्क्यान क्रम निर्धारण गर्छ।

`SelectToken::slot_idx` ले स्लट नम्बर पढ्छ, `recv` ले सम्बन्धित रिसेभरबाट सन्देश लिन्छ; token उपभोग नगरि डिस्ट्रक्सन हुँदा पूर्व-आरक्षित स्लट रिहा हुन्छ।

`state` ले चयनकर्ता र विभिन्न च्यानलहरूबीच साझा गरिने `sel_state::SelState` फिर्ता गर्छ; चयनकर्ता आफैँ थ्रेडहरूबीच साझा हुँदैन भएकाले अन्य थ्रेडहरूले यसलाई प्रतीक्षा अवस्था अवलोकन गर्न (`is_waiting_sc`) प्रयोग गर्न सक्छन्।

धेरै रिसिभर प्रकार समान हुँदा `TypedSelect` प्रयोग गर्न सकिन्छ: यसले सिग्नेचरमा रिसिभर प्रकार निश्चित गर्छ र रनटाइममा `SelectMode::Rr` प्रयोग गर्ने `Select` नै हुन्छ, स्लट, बिटम्याप, समान-प्रकार स्क्यानिङ र जगाउने प्रोटोकल पूर्णतः समान रहन्छन्; टाइप प्यारामिटरले केवल कम्पाइल-टाइममा भिन्न प्रकारका रिसिभर अस्वीकार गर्छ। इन्टरफेस `Select` जस्तै छ: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt` मा थप `select_timeout_async` उपलब्ध हुन्छ। `TypedToken::slot_idx` ले स्लट दिन्छ र `recv(&R)` ले सन्देश निकाल्छ।

तलको डेमो `examples/typed_select.rs` सँग मेल खान्छ:

```rust
//! समान प्रकारका च्यानलहरूमा प्रकार-निश्चित `TypedSelect` प्रयोग गर्ने प्रदर्शन।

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

`Multiplex::new()` ले आइसामोरफिक बहु-स्ट्रिम मल्तिप्लेक्सर सिर्जना गर्छ, `bounded_tx`, `bounded_tx_with_weight` ले सेन्डर जोडेर `MTx` फर्काउँछ। ब्लकिङ खाली पार्ने `try_recv`, `recv`, `recv_timeout` प्रयोग गर्छ, एसिन्क्रोनस खाली पार्ने `recv_async`, `recv_with_timer` प्रयोग गर्छ, `recv_timeout_async` `rt` मा टाइमर वुल पुनर्वापत गर्छ। प्रत्येक च्यानलले प्रत्येक चक्रमा वजन बराबर सम्म सन्देश खाली पार्छ, `DEFAULT_WEIGHT` 128 छ।

### वान-साट च्यानल

`oneshot::channel()` ले `(OneshotTx, OneshotRx)` फर्काउँछ। सेन्डरको `send(self, val)` एकपटक मात्र कल गर्न सकिन्छ; रिसिभरले `try_recv`, `recv` र `recv_timeout` बाट ब्लक गरेर पढ्न सक्छ, वा सिधै `Future` का रूपमा प्रयोग गरी `recv_with_timer` कल गरेर एसिङ्क रूपमा पर्खन सक्छ; `rt` सक्रिय भएपछि `recv_timeout_async` र `bind_ui_wake` उपलब्ध हुन्छन्।

`OneshotPool::new(cap)` ले बढीमा `cap` वटा कर्नल केश गर्छ, `channel()` ले लिन्छ र पूरा भएपछि फर्काउँछ, पछाडीको अनुरोधले केश कर्नल पुनर्वापतमा प्राथमिकता दिन्छ।

### बन्द ब्रोडकास्ट

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` ले `CloseHandle` र रिसेभर फर्काउँछन्।

`CloseHandle` क्लोन गर्न सकिन्छ; `tx_cnt` ले बाँकी ह्यान्डलहरूको सङ्ख्या फिर्ता गर्छ र `close` ले वर्तमान ह्यान्डल स्पष्ट रूपमा खपत गर्छ; पठन ह्यान्डलको `is_closed` ले सबै प्राप्ति एन्डपोइन्टहरू निस्किसकेका छन् कि छैनन् भन्ने जनाउँछ। अन्तिम ह्यान्डल रिलिज हुँदा प्राप्ति एन्डपोइन्टको `recv` ले बन्द हुने त्रुटि फिर्ता गर्छ।

### प्रतीक्षा समूह

`WaitGroup::new`, `with_data` र `with_threshold` ले वेटिङ समूह बनाउँछन्; `guard` बाट `WaitGuard` निर्माण हुन्छ, जसको डिस्ट्रक्टरले काउन्ट एकले घटाउँछ; `set_threshold` ले जगाउने थ्रेसहोल्ड गतिशील रूपमा समायोजन गर्छ; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` र `wait_async` ले जानकारी पुछ्छन् र पर्खन्छन्; `rt` सक्रिय भएपछि `bind_ui_wake` पनि उपलब्ध हुन्छ।

`InlineWaitGroup` ले स्थिर जनेरिकमा सीमा दिन्छ, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` प्रदान गर्छ, आफैँ संरचनाभित्र इनलाइन गर्न सकिन्छ।

### मेमोरी मापन

`examples/mem_audit.rs` ले गणना-आवटक प्रतिष्ठान गर्छ, प्रत्येक च्यानलको लागि तीनवटा वास्तविक हिप आवंटन इभेन्ट प्रिन्ट गर्छ: निर्माण पछि, एक सन्देश पठाउने पछि, र खाली पारेपछि अझै रहने रिर्जभ ब्लक।

```sh
cargo run -p hio_chan --example mem_audit
```

इनलाइन भाग अर्को `size_of` ले छुट्टाछुट्टै प्रिन्ट गर्छ। बान्डेड रिङ र सन्देश ब्लक मुख्यतया हिप भागमा, ह्यान्डल र लेन-बाँड लेन एरेहरू मुख्यतया इनलाइन भागमा।

### एकिकृत सञ्चालन र त्रुटि

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ले जनेरिक कोडले सम-प्रकार एण्डपवाइट एकै ढंगले प्रक्रिया गर्न दिन्छ।

त्रुटि सञ्चालन अनुसार छुट्टाउँछ: `TrySendErr` मा `Full`, `Closed` छ, `SendErr` ले रिसेभर सबै बन्द भयो भन्ने, `SendTimeoutErr` मा `Timeout`, `Closed` छ, `TryRecvErr` मा `Empty`, `Closed` छ, `RecvErr` ले सेन्डर सबै बन्द भयो भन्ने, `RecvTimeoutErr` मा `Timeout`, `Closed` छ। सेन्ड विफल त्रुटि सबै `into_inner` बाट सन्देश फिर्ता लिन सकिन्छ।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }
