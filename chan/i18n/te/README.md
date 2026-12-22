# hio_chan

hio యొక్క ఛానెల్ లైబ్రరీ: ఒకే lock-free క్యూ కేర్న్‌లు blocking endpoints మరియు async endpoints ను ఒకేసారి అందిస్తాయి.

ఛానెల్ సృష్టించబడుతున్నప్పుడు static రకం నిర్దీకరించబడుతుంది, ఎండ్‌పాయింట్లు zero-copy తో దిశ మార్చుకోగలవు. suspend మరియు wakeup వేటింగ్ నోడ్‌లు భవిష్యత్తు లేదా caller stack frame పై fixed గా ఉంటాయి, సాధారణ send/recv లో heap memory అసైన్మెంట్ జరగదు.

## పనితీరు మోలింపు

${ ./bench.md }

## ప్రధాన లక్షణాలు

- stack-fenced wait node: `SingleWait` ఛానెల్ కోర్ లోపలికి inline చేయబడింది, `WaitNode` నేరుగా `RecvFut`, `SendFut` యొక్క field గా ఉంటుంది, async suspend మరియు blocking suspend ఒకే state machine ను share చేస్తాయి, wait path లో boxing జరగదు.
- static రకాలు: `spsc`, `mpsc`, `mpmc` compile-time లో queue implementation, production & consumption cardinality, మరియు wait registry ని ఎంచుకుంటాయి; `Single` మరియు `Multi` handle clone చేయగలదా లేదా cross-thread share చేయగలదా అని నిర్దేశిస్తాయి.
- blocking & async endpoints మధ్య interchange: నాలుగు construction combinations blocking send/recv, async send/recv, మరియు mixed send/recv కనుగుంటాయి; `into_async`, `into_blocking` kernel ownership ను direct గా transfer చేస్తాయి, data copy చేయవు.
- single atomic read-modify-write one-shot channel: `oneshot` sender మరియు receiver లోని exit flag లతో kernel ownership ని నిర్ణయిస్తుంది, completed round లో receiver పై atomic operation లేదు; `OneshotPool` kernel ను reuse చేసి repeat allocation ని నివారించుతుంది.
- close broadcast: `NullQueue` messages carry చేయదు, కేవలం అన్ని senders closed అని broadcast చేస్తుంది; `CloseHandle` cloneable, final handle drop లేదా explicit `close` చేసినప్పుడు receiver wakeup అవుతుంది.
- compact wait group: `WaitGroup` wait bit, guard count, owner count ను single 64-bit atomic word లో pack చేస్తుంది, `guard` మరియు guard destructor ఏ ఒక్కరూ atomic update ఒకసారి చేస్తాయి; `InlineWaitGroup` నేరుగా embed చేయవచ్చు.
- రూటింగ్ ప్రిమిటివ్‌లు：`Select` గరిష్ఠంగా 64 ఛానెళ్ల ఆగమన ఈవెంట్‌లను బిట్‌మ్యాప్‌తో నమోదు చేస్తుంది，పరిమితి దాటితే అవసరాన్నిబట్టి ఓవర్‌ఫ్లో వర్డ్‌లను జతచేస్తుంది，బ్లాకింగ్ మరియు అసింక్రనస్ నిరీక్షణకు మద్దతు ఇస్తుంది；యాక్టివ్ స్లాట్‌లు ఏకరూపంగా ఉన్నప్పుడు మొత్తం రౌండ్ స్కాన్ మోనోమార్ఫిక్ ఫంక్షన్‌లోనే పూర్తవుతుంది。`TypedSelect` సిగ్నేచర్‌లో రిసీవర్ రకాన్ని స్థిరపరుస్తుంది，రన్‌టైమ్‌లో `Select` వాడే అదే రౌండ్-రాబిన్ రూటింగ్ మార్గాన్ని వెళ్తుంది，టైప్ పారామీటర్‌ల సాయంతో కంపైల్ టైమ్‌లో భిన్న రకాల రిసీవర్‌లను మాత్రమే తిరస్కరిస్తుంది；`Multiplex` ప్రతి ఛానెల్ వెయిట్ ప్రకారం ఏకరూప ఛానెళ్లను ఖాళీ చేస్తుంది。
- same-thread channel: `*_local_async` `!Send` endpoints ను return చేస్తుంది, compiler రెండు ends ఒకే thread లో ఉండేలా ensure చేస్తుంది, kernel అందువల్ల అన్ని cross-core wakeup fences ను disable చేస్తుంది.
- ప్లాట్‌ఫార్మ్ మరియు కెపాసిటీ ఆధారంగా వేక్-అప్ ప్రోటోకాల్‌ను ఎంపిక చేయడం: క్రాస్-త్రెడ్ ఎండ్‌పాయింట్‌ను నిర్మాణం చేసేటప్పుడు `barrier::light_barrier_free()` మరియు కెపాసిటీ ఆధారంగా ప్రోటోకాల్ నిర్ణయించబడుతుంది, Linux లో త్వరిత `membarrier` నమోదైంది, Windows లో పెద్ద కెపాసిటీ మరియు అనంత (బౌండెస్‌ఫ్రీ) ఎండ్‌పాయింట్‌లు "హాట్ పాత్‌లో శూన్య హార్డ్‌వేర్ ఫెన్స్ + స్టాల్‌సైడ్‌లో ఒకసారి ప్రోసెస్-లెవెల్ రిఫ్రెష్" అనే అసౌష్టవ ప్రోటోకాల్‌ను అనుసరిస్తాయి, చిన్న కెపాసిటీ (`cap <= ASYNC_SC_MAX_BOUND`, 256) మరియు మిగతా ప్లాట్‌ఫార్మ్‌లలో సౌష్టవ SC నిలుస్తుంది, `shared::async_sc_bounded` చూడండి.
- optional runtime integration: `rt` enable చేస్తే, same-core wakeup 0 atomic LIFO queue లో enqueue అవుతుంది, timeout 4KB timer wheel ను reuse చేస్తుంది, మరియు 1Hz hook పై segmented queue యొక్క idle blocks ను reclaim చేస్తుంది.

## feature gating

- డిఫాల్ట్ బిల్డ్ (ఖాళీ ఫీచర్‌లు): ఛానెల్‌లు, బ్లాకింగ్ మరియు అసింక్ ఎండ్‌పాయింట్‌లు, రౌటింగ్, వేట్ గ్రూప్‌లు, వన్‌షాట్ ఛానెల్‌లు మరియు క్లోజ్ బ్రాడ్‌కాస్ట్
- `rt` (డిఫాల్ట్ కాదు): [hio_exec](https://docs.rs/hio_exec) పరిచయం; అసింక్ ఎండ్‌పాయింట్‌లకు `send_timeout`, `recv_timeout`, అలాగే `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` మరియు UI వేక్ గేట్ జోడింపు
- `spin-stats` (డిఫాల్ట్ కాదు): త్రెడ్-లాకల్ సెలెక్టర్ కౌంటర్లు (`spin_stat::Stats`, `take` మరియు `record_*`) మరియు `hio_queue/spin-stats` ట్రాన్స్‌ఫర్, రౌటర్ త్రెడ్ ఆధారంగా స్లాట్ ప్రోబ్ గణనలను నమోదు చేస్తుంది; డిఫాల్ట్‌గా ఆఫ్ అయినప్పుడు గణన ఖర్చు సున్నా

`rt` మోడ్యులు సామంహులు `pub(crate)`, బాహ్యంగా ప్రదర్శించబడదు; పనిచేయించిన తర్వాత కేవలం crate మూలం ద్వారా `TrimSpare` ను ఎగుమతి చేస్తుంది, UI జాగ్రత్త ద్వారం `ui_wake` మోడ్యులు మరియు `ChanUiGate` ద్వారా ఎగుమతి చేయబడుతుంది.

async endpoints `rt` పై depend చేయవు: `send`, `recv` zero-boxing futures generate చేస్తాయి, `send_with_timer`, `recv_with_timer` arbitrary timer futures ను accept చేస్తాయి.

## file layout

- `src/lib.rs`: module declarations, endpoints & error type re-exports, అలాగే `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` unified trait.
- `src/error.rs`: ఛానెల్ operations & timeout error types.
- `src/block_tx.rs`: blocking sender `Tx`, `MTx` మరియు `WeakTx`.
- `src/block_rx.rs`: blocking receiver `Rx`, `MRx`, `WeakRx` మరియు iterator views.
- `src/async_tx.rs`: async sender `AsyncTx`, `MAsyncTx` మరియు zero-boxing send future `SendFut`.
- `src/async_rx.rs`: async receiver `AsyncRx`, `MAsyncRx` మరియు zero-boxing recv future `RecvFut`.
- `src/local.rs`: same-thread endpoints `LocalTx`, `LocalRx` మరియు `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-constructor constructor, అలాగే `Ring`, `One`, `Seg` type aliases.
- `src/mpsc.rs`: బహు-ప్రాడ్యూసర్ ఒక-కన్సయూమర్ నిర్మాణకర్త, మరియు `Ring`, `One`, `Seg`, `SegFifo`, `Null` రక అలియాస్‌లు.
- `src/mpmc.rs`: బహు-ప్రాడ్యూసర్ బహు-కన్సయూమర్ నిర్మాణకర్త, మరియు `Ring`, `One`, `Seg`, `SegFifo`, `Null` రక అలియాస్‌లు.
- `src/flavor.rs`：`Flavor`、`FlavorMp`、`FlavorMc`、`FlavorSelect`、`Single`、`Multi` స్థిర రక నిర్వచనాలు.
- `src/shared.rs`: `ChanShared` kernel, 128-byte cache line తో queue & cold refcount విభజన.
- `src/wait/`: ప్రతీక్షా నమోదుపత్రం `WaitReg`, అడ్డంకి అనుభవం `BlockNode`, భవిష్యత్తులో స్థిరపరచదగిన అసింక్రస్ అనుభవం `WaitNode` మరియు ఇన్‌లైన్ `SingleWait`.
- `src/wait_multi.rs`：బహు-వేచిచూపు రిజిస్ట్రీ `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` మరియు `SelectRx`, అసింక్రస్ ప్రవేశ ద్వారం మరియు స్లాట్ అంప్లిమెంటేషన్‌లతో.
- `src/typed.rs`：`Select` యొక్క ఏకరూప టైప్ షెల్‌లు `TypedSelect` మరియు `TypedToken`，టైప్ పారామీటర్‌లతో కంపైల్ టైమ్‌లో రిసీవర్‌ను స్థిరపరుస్తాయి。
- `src/sel_state.rs`: `Select` మరియు `Multiplex` share చేసే lock-free arrival bitmap & wait state.
- `src/mux.rs`: weighted batch drain `Multiplex`, `Mux` మరియు `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: one-shot channel `OneshotTx`, `OneshotRx` మరియు kernel pool `OneshotPool`.
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` మరియు `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` మరియు `WaitGuard`.
- `src/stream.rs`: timer race helper మరియు reusable `AsyncStream`, `AsyncSink` polling state.
- `src/rt.rs`: `rt` లక్షణం క్రింద ప్రైవేట్ మోడ్యులు, `TrimSpare` మరియు ఖాళీ బ్లక్ పునర్వినియోగం హుక్‌లను అందిస్తుంది, కేవలం crate మూలం ద్వారా `TrimSpare` ను ఎగుమతి చేస్తుంది.
- `src/ui_wake.rs`: `rt` ఫీచర్ కింద ఒకే-ఎడ్జ్ UI వేక్-అప్ గేట్ `ChanUiGate`; [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs)లోని `SleepGate`ను పునఃఉపయోగిస్తుంది.
- `src/spin_stat.rs`: `spin-stats` ఫీచర్‌పై త్రెడ్-లాకల్ సెలెక్టర్ గణన మోడ్యూల్ (`Stats`, `take` మరియు `record_*`).
- `examples/basic.rs`: blocking routing మరియు blocking-to-async conversion యొక్క complete demo.
- `examples/typed_select.rs`：సమాన-రక చానెల్ `TypedSelect` యొక్క బ్లాకింగ్ మార్గ-ఎంపిక ప్రదర్శన.
- `examples/mem_audit.rs`: idle channel resident memory లెక్కించి, construction, single send, మరియు drain తర్వాత అని మూడు విభాగాలలో allocation events ని report చేస్తుంది.

## వినియోగం మరియు ఇంటర్‌ఫేస్

క్రింద ఉన్న complete example `examples/basic.rs` కు అనుగుణం:

```rust
//! blocking & async mixed hio_chan, Select routing, మరియు rt timeout demo.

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
  // 1. blocking MPSC మరియు OS threads పై multi-channel Select.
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

  // 2. blocking producer -> async hio_exec receiver, 4KB timer wheel timeout తో.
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

demo output రెండు lines: `blocking select received: ["alpha", "beta"]` (రెండు producer threads క్రమం ప్రకారం) మరియు `hybrid async value: 42`. రెండవ భాగం `rt` feature enable అయి ఉండాలి.

### constructors

`hio_chan::spsc`, `mpsc`, `mpmc` ఏదేని next functions export చేస్తాయి:

- `bounded_block(cap)`：పరిమిత వలయం，బ్లాకింగ్ సీండర్ మరియు బ్లాకింగ్ రీసీవర్.
- `bounded_async(cap)`：పరిమిత వలయం，అసింక్రోనస్ సీండర్ మరియు అసింక్రోనస్ రీసీవర్.
- `bounded_block_async(cap)`：పరిమిత వలయం，బ్లాకింగ్ సీండర్ మరియు అసింక్రోనస్ రీసీవర్.
- `bounded_async_block(cap)`：పరిమిత వలయం，అసింక్రోనస్ సీండర్ మరియు బ్లాకింగ్ రీసీవర్.
- `one_block()`、`one_async()`：సామర్థ్యం 1 హాండ్-ఆఫ్ క్యూ.
- `unbounded_block()`、`unbounded_async()`：అనంత భాగీయ క్రీగ్.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: unbounded segmented queue యొక్క global FIFO variant (`SegFifo`), ticket number తో అన్ని producers మధ్య, handle cross-thread move తర్వాత కూడా reception order ని ensure చేస్తుంది, అధికం multi-producers ఒకే ticket line ను share చేయడం. `mpmc` మరియు `mpsc` రెండూ provide చేస్తాయి.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` మరియు `mpsc` యొక్క same-thread channel, `LocalTx` మరియు `LocalRx` return చేస్తుంది.
- `mpsc` మరియు `mpmc` లో `null_block()`, `null_async()` కూడా ఉన్నాయి: close broadcast channel, `CloseHandle` మరియు receiver return చేస్తుంది.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` మరియు `new::<F, S, R>()`: అధ్యయనం `Flavor` నుండి ఎండ్‌పాయింట్‌లను నిర్మాణం; `build_sc` రెండు వైపులనూ జాగ్రత్త అనుసంధానాన్ని అవసరం చేస్తుంది.

నిర్మాత ఎండ్‌పాయింట్ జంట అలీసులను పరిచయం చేస్తుంది: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` మరియు `AsyncBlockPair<F>`; `spsc` మరియు `mpsc` లోనే అదే ధ్రేడ్‌లో `LocalPair<F>` అదనంగా ఉంది.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` మరియు `mpsc::unbounded_local_async()` యొక్క `Seg` producer thread ప్రకారం sharded unbounded queue: ఒకే producer thread లోని sends strict FIFO, వేల different producers మధ్య order guarantee లేదు. sharding thread ఆధారంగా ఉంటుంది send handle కాదు, అందువల్ల `MTx`, `MAsyncTx` handle ని వేరే thread కు move చేసిన తర్వాత, ఆ handle యొక్క previous messages అ కొత్త thread నుండి పంపిన messages కంటే తర్వాత receive అవ్వవచ్చు. cross-thread move తర్వాత single-handle order ని maintain చేయాలంటే, ఆ handle ను ఒక thread లో fixed గా ఉంచుని send చేయండి, లేదా మీరే synchronization చేసి send చేయండి.

global order అవసరమైతే `mpsc::unbounded_block_fifo()` లేదా `mpsc::unbounded_async_fifo()` (`SegFifo`) వాడండి: ఇది single ticket chain ని maintain చేస్తుంది, receiver అన్ని producers నుండి పంపిన messages ను send order లో చూస్తుంది, handle cross-thread move అయినా order తప్పుదు; అధికం multi-producers ప్రతి message send లో ఒకే ticket cache line పై contention, producer count పెరిగేకొద్ది throughput తగ్గుతుంది. throughput priority మరియు single-thread లోని order మాత్రమే depend అయితే default `Seg` వాడండి.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` యొక్క `Seg` కూడా producer thread ప్రకారం sharded: 16 independent `MpmcSeg` lanes ఏదొకటి multiple producers & multiple consumers ని handle చేస్తాయి, consumers lanes మధ్య round-robin scan చేస్తాయి. ఒకే producer thread లో FIFO, వేల producers మధ్య order లేదు; handle cross-thread move ప్రభావం `mpsc` తో same. single-handle cross-thread order లేదా global ticket order అవసరమైతే `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) వాడండి, ఇది single `tail`/`head` chain కి తిరిగి వస్తుంది, అధికం అన్ని threads ఒకే ticket line పై contention.

రెండు default `Seg` లోని 16 lanes on-demand install అవుతాయి, ప్రతి lane 1 / 2 spare blocks మాత్రమే cache చేస్తుంది, empty channel resident memory ~1.2 KB (MPSC) మరియు 0.9 KB (MPMC), single-lane `SegFifo` ~2.0 KB మరియు 1.4 KB (`u64` payload). unused lanes message blocks assign చేయవు, ప్రతి producer lane మొదటి send వేళే wrapper install చేసి మొదటి block assign చేస్తుంది (`u64` లో wrapper 512 bytes, block 2072 / 1024 bytes); consumer `used` bitmap ప్రకారం scan చేస్తుంది, single producer high-numbered lane లో ఉన్నా ఒకే lane మాత్రమే probe అవుతుంది. channels ఎక్కువ, send threads తక్కువ అయితే `Ring` లేదా `SegFifo` prioritize చేయండి.

### blocking endpoints

`Tx`, `MTx` లకు `try_send`, `send`, `send_timeout`, `send_batch` మరియు `send_batch_vec` అందుబాటులో ఉన్నాయి; `Rx`, `MRx` లకు `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` అందుబాటులో ఉన్నాయి.

రెండు ends లో `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` query status ఉన్నాయి, `into_async` async endpoint కి convert చేస్తుంది. `MTx`, `MRx` యొక్క `downgrade` `WeakTx`, `WeakRx` ఇస్తుంది, weak handles channel lifetime ని extend చేయవు.

### async endpoints

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` లకు `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, అలాగే `send_with_timer`, `recv_with_timer` అందుబాటులో ఉన్నాయి. `rt` పనిచేయించిన తర్వాత `send_timeout`, `recv_timeout`, `bind_ui_wake` మరియు `register_reclaim` అదనంగా ఉన్నాయి. `MAsyncTx`, `MAsyncRx` ల `downgrade` నుండి `WeakAsyncTx`, `WeakAsyncRx` పరిచయం చేయబడుతుంది, యావ్ హ్యాండుల్స్ ఛానల్ జీవితకాలాన్ని విస్తరించవు.

`AsyncTx`, `AsyncRx` ఒకే వెయిటింగ్-స్లాట్ రిజిస్ట్రీని ఉపయోగిస్తాయి; `send`, `recv` మరియు వాటి టైమర్ వేరియంట్‌లు `&mut self`ను ఎక్స్‌క్లూజివ్‌గా ఎడ్య్ చేస్తాయి, అందువల్ల ఒకే ఎండ్‌పాయింట్‌లో ఒక్క పెండింగ్ future మాత్రమే ఉండగలదు; `MAsyncTx`, `MAsyncRx` మల్టీ-వెయిటర్ రిజిస్ట్రీని ఉపయోగిస్తాయి, `&self`నే ఉపయోగిస్తాయి, సమాంతరంగా వేచి ఉండగలవు.

`AsyncStream`, `AsyncSink` నిర్మాణ సమయంలో వరుసగా `AsyncRx`, `AsyncTx`ను ఎక్స్‌క్లూజివ్‌గా ఎడ్య్ చేస్తాయి (`new(&mut rx)`, `new(&mut tx)`); పునరావృత పోల్‌ల మధ్య future స్థితిని నిలుపుకుని, select లూప్‌లో పంపడం/స్వీకరించడాన్ని పదేపదే పోల్ చేయడానికి ఉపయోగిస్తాయి.

### సమ-థ్రెడ్ చానెల్

రెండు ends ఒకే thread లో ఉన్నప్పుడు, wakeup protocol యొక్క fences కేవలం cost మాత్రమే. `spsc::bounded_local_async`, `mpsc::bounded_local_async` మొదలైన constructors `LocalTx`, `LocalRx` return చేస్తాయి, వాటి `PhantomData<Rc<()>>` endpoints మరియు `send`, `recv` generate చేసే futures లన్నీ `!Send` గా ఉండేలా చేస్తుంది, compiler cross-thread move ని reject చేస్తుంది, kernel దాన్ని ఆధారంగా `sc_fence`, `light_barrier` మరియు parked-side fences skip చేస్తుంది.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// ఒకే thread లో non-blocking send/recv నేరుగా చేయవచ్చు, alternating అయితే ఎప్పటికీ suspend అవ్వదు.
tx.try_send(1).expect("space ఉంది");
assert_eq!(rx.try_recv().expect("queue లో ఉంది"), 1);

// ring full అయితే send future wakeup register చేస్తుంది, same-thread వ్యతిరేక end dequeue అవడం వేచి ఉంటుంది.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` లో `try_send`, `send`, `try_send_batch` మరియు status queries ఉన్నాయి, `LocalRx` లో `try_recv`, `recv`, `try_recv_batch` మరియు status queries ఉన్నాయి. `mpsc` యొక్క `LocalTx` ఒకే thread లో `clone` చేయవచ్చు, `spsc` యొక్క clone చేయలేరు.

same-thread endpoints blocking send/recv, `into_blocking`, weak handles, `Select` registration మరియు `register_reclaim` provide చేయవు: ఈ interfaces kernel ని వేరే thread కి hand over చేస్తాయి లేదా cross-thread boundary introduce చేస్తాయి, fence-free premise తో conflict అవుతుంది.

### wakeup protocol

థ్రెడ్‌ల మధ్య ఎండ్‌పాయింట్‌లకు రెండు క్లోజ్డ్ Dekker ఎడ్జ్ మార్గాలు ఉన్నాయి; నిర్మాణ సమయంలో ప్లాట్‌ఫామ్ మరియు కెపాసిటీ ఆధారంగా రెండింటిలో ఒకదాన్ని ఎంచుకుంటారు (`shared::async_sc` / `shared::async_sc_bounded`). బ్లాకింగ్ ఎండ్‌పాయింట్‌లు మరియు అసింక్రనస్ ఎండ్‌పాయింట్‌లు ఒకే నియమాన్ని అనుసరిస్తాయి; హైబ్రిడ్ నిర్మాణంలో మాత్రమే బ్లాకింగ్ ఎండ్‌పాయింట్‌ను అసమమిత మార్గానికి స్థిరపరుస్తారు:

- asymmetric: hot path లో producer కేవలం `light_barrier` మాత్రమే చేస్తుంది, Linux లో `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (లేదా Windows) register అయితే అది `compiler_fence`, అంటే ప్రతి message కు zero hardware fences; parked side ఒకసారి process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) pay చేస్తుంది.
- symmetric SC: రెండు ends publish & probe మధ్య ఒక్కొక్క `fence(SeqCst)` execute చేస్తాయి, ప్రతి message కు ~7.5 ns, కానీ parking కు process-level refresh అవసరం లేదు.

అసమూల్య పద్ధతి ప్రతి సందేశానికి రెండు ఫెన్స్‌లను ఆదా చేస్తుంది, ఖర్చు నిజంగా పార్కింగ్ జరిగినప్పుడు మాత్రమే. పార్కింగ్ రేటు తక్కువగా ఉన్నప్పుడు అది వేగంగా ఉంటుంది (థ్రూ‌పట్ సన్నివేశాలలో −25% −44%), కానీ పార్కింగ్ సాంద్రత ఎక్కువగా ఉన్నప్పుడు 1.5–1.6 రెట్లు నెమ్మదిస్తుంది (కెపాసిటీ 1 పింగ్-పాంగ్ రూపం). అందువల్ల బౌండెడ్ ఎండ్‌పాయింట్‌లకు డిఫాల్ట్: `cap <= ASYNC_SC_MAX_BOUND` (256) అయితే SC, `cap > 256` మరియు అంబౌండెడ్ ఎండ్‌పాయింట్‌లు ప్లాట్‌ఫార్మ్ డిఫాల్ట్ అసమూల్య ప్రోటోకాల్‌ను అనుసరిస్తాయి; `Multiplex` ప్రతి స్ట్రీమ్ తన సామర్థ్యం ప్రకారం వైపును ఎంచుకుంటుంది. `chan/rt_*_park` సన్నివేశాలకు `_asym` పోలిక లైన్‌లు, `chan/rt_*_b100` సన్నివేశాలకు `_sc` పోలిక లైన్‌లు ఉంటాయి; `./tool/benchGuard.js` వాటి మధ్యమానిక నిష్పత్తితో ఈ నియమం రెండు వైపులను కాపాడుతుంది.

### routing

`Select::new(mode)` సెలెక్టర్‌ను సృష్టిస్తుంది; `add` ఒక `Result<usize, SelectError>`ను తిరిగి ఇస్తుంది, విజయం సంభవించినప్పుడు స్లాట్ సంఖ్యను కలిగి ఉంటుంది; `remove` నమోదును రద్దు చేస్తుంది, `active_cnt` నమోదు చేసిన ఛానెల్‌ల సంఖ్యను లెక్కిస్తుంది. ఒకే రిసీవింగ్ ఎండ్‌పాయింట్ సెలెక్టర్‌లో గరిష్ఠంగా ఒక స్లాట్‌ను మాత్రమే ఆక్రమించగలదు; సింగిల్-వెయిటర్ (SPSC/MPSC) రిసీవింగ్ ఎండ్‌పాయింట్ ఒకే సమయంలో ఒక్క సెలెక్టర్‌కు మాత్రమే బైండ్ అవగలదు; ఈ నియమాల్లో ఏదైనా ఉల్లంఘించినప్పుడు `SelectError::AlreadySelected` తిరిగి వస్తుంది, అస్థిర బైండింగ్ మార్పులేకుండా ఉంటుంది. మల్టీ-వెయిటర్ (MPMC) రిసీవింగ్ ఎండ్‌పాయింట్‌ను అనేక సెలెక్టర్‌లు పంచుకోవచ్చు. సెలెక్టర్ గరిష్ఠంగా `sel_state::SLOT_CAP` స్లాట్‌లను నమోదు చేయగలదు; దానిని దాటినప్పుడు `add` `SelectError::Full` తిరిగి ఇస్తుంది; తిరస్కరించబడిన `add` రెడీ బిట్‌మ్యాప్‌ను మార్చదు, నమోదు ఖర్చు ఇప్పటికే నమోదు చేసిన ఛానెల్‌ల సంఖ్యపై ఆధారపడదు.

blocking wait కు `try_select`, `select`, `select_timeout`; async wait కు `select_async`, `select_with_timer`, `select_timeout_async` `rt` పై timer wheel reuse చేస్తుంది. `SelectMode` యొక్క `Rr`, `Rand`, `Bias` multiple channels simultaneously ready అయినప్పుడు scan order ని నిర్ణయిస్తాయి.

`SelectToken::slot_idx` slot index ని read చేస్తుంది, `recv` corresponding receiver నుండి message తీసుకుంటుంది; token consumed అవ్వకే drop అయితే pre-reserved slot release అవుతుంది.

`state` సెలెక్టర్ మరియు ప్రతి ఛానెల్ పంచుకునే `sel_state::SelState`ను తిరిగి ఇస్తుంది; ఇతర థ్రెడ్‌లు దాని ద్వారా వెయిటింగ్ స్థితిని పరిశీలించవచ్చు (`is_waiting_sc`), ఎందుకంటే సెలెక్టర్‌నే థ్రెడ్‌ల మధ్య పంచుకోబడదు.

కొన్ని రసీవర్ రకాలు ఒకేలా ఉన్నప్పుడు `TypedSelect` వాడవచ్చు: ఇది సిగ్నేచర్‌లో రసీవర్ రకాన్ని స్థిరపరుస్తుంది, రన్‌టైమ్‌లో ఇది సరళంగా `SelectMode::Rr` తో పనిచేసే `Select` అవుతుంది, స్లాట్‌లు, బిట్‌మ్యాప్, సమాన రకం స్కానింగ్ మరియు వేక్ ప్రోటోకాల్ పూర్తిగా ఒకేలా ఉంటాయి; రక పరామితులు కంపైల్-టైమ్‌లో వేరూ రకాల రసీవర్‌లను ఖండించడానికి మాత్రమే బాధ్యత. `Select` తో ఇంటర్‌ఫేస్ ఒకేలా ఉంటుంది: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, `rt` పై అదనంగా `select_timeout_async` ఉంది. `TypedToken::slot_idx` స్లాట్‌ను ఇస్తుంది, `recv(&R)` సందేశాన్ని తీసుకుంటుంది.

క్రింద ఉన్న demo `examples/typed_select.rs` కు అనుగుణం:

```rust
//! ఒకే రకం ఛానెల్‌లపై టైప్-స్థిరమైన `TypedSelect` ఉపయోగాన్ని ప్రదర్శిస్తుంది.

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

`Multiplex::new()` isomorphic multi-stream multiplexer ని create చేస్తుంది, `bounded_tx`, `bounded_tx_with_weight` send endpoints ని attach చేసి `MTx` return చేస్తాయి. blocking drain కు `try_recv`, `recv`, `recv_timeout`; async drain కు `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` పై timer wheel reuse చేస్తుంది. ప్రతి channel ప్రతి round లో maximum weight messages drain అవుతాయి, `DEFAULT_WEIGHT` 128.

### ఒక-సారి చానెల్

`oneshot::channel()` `(OneshotTx, OneshotRx)` తిరిగిస్తుంది. సెండర్ `send(self, val)` ఒకసారి మాత్రమే పిలువబడవచ్చు; రసీవర్ `try_recv`, `recv`, `recv_timeout` తో బ్లాకింగ్ పఠనం చేస్తుంది, లేదా ప్రత్యక్షంగా `Future` గా పనిచేస్తుంది లేదా `recv_with_timer` పిలిచి అసింక్‌గా వేచి ఉండవచ్చు; `rt` ఆన్ చేసిన తర్వాత `recv_timeout_async` మరియు `bind_ui_wake` అందుబాటులో ఉంటాయి.

`OneshotPool::new(cap)` maximum `cap` kernels ను cache చేస్తుంది, `channel()` తీసుకుని complete అయిన తర్వాత తిరిగి ఇస్తుంది, subsequent requests cached kernels ను prioritize చేస్తాయి.

### close broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` మరియు receiver return చేస్తాయి.

`CloseHandle`ను క్లోన్ చేయవచ్చు; `tx_cnt` మిగిలి ఉన్న హ్యాండిల్‌ల సంఖ్యను తిరిగి ఇస్తుంది; `close` ప్రస్తుత హ్యాండిల్‌ను స్పష్టంగా వినియోగిస్తుంది; సెండింగ్ హ్యాండిల్‌లోని `is_closed` అన్ని రిసీవింగ్ ఎండ్‌పాయింట్‌లు బయటపడ్డాయో లేదో నివేదిస్తుంది. చివరి హ్యాండిల్ విడుదలైనప్పుడు, రిసీవింగ్ ఎండ్‌పాయింట్‌లోని `recv` క్లోజ్ ఎర్రర్‌తో తిరిగి వస్తుంది.

### wait group

`WaitGroup::new`, `with_data`, `with_threshold` వేట్ గ్రూప్‌ను సృష్టిస్తాయి; `guard` ద్వారా `WaitGuard` ఉద్పన్నమవుతుంది, గార్డ్ డీస్ట్రక్షన్ సమయంలో కౌంట్‌ను ఒకటి తగ్గిస్తుంది; `set_threshold` డైనమిక్‌గా వేక్ త్రెషోల్డ్‌ను సర్దుబాటు చేస్తుంది; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` క్వరీ మరియు వేచి ఉండాలు, `rt` ఆన్ చేసిన తర్వాత అదనంగా `bind_ui_wake` ఉంది.

`InlineWaitGroup` const generic తో threshold ని specify చేస్తుంది, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` provide చేస్తుంది, నేరుగా struct లో embed చేయవచ్చు.

### memory measurement

`examples/mem_audit.rs` counting allocator ని install చేస్తుంది, ప్రతి channel type కు మూడు exact heap allocation events print చేస్తుంది: construction తర్వాత, single message send తర్వాత, మరియు drain తర్వాత ఇంకా hold చేస్తున్న spare blocks.

```sh
cargo run -p hio_chan --example mem_audit
```

inline portion వేలగా `size_of` తో print అవుతుంది. bounded rings & message blocks heap portion లో dominant, handles & sharded lane arrays inline portion లో dominant.

### ఏకీకృత ఆపరేషన్లు మరియు లోపాలు

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` generic code కు same-category endpoints ను unified గా handle చేయడానికి allow చేస్తాయి.

errors operation ప్రకారం differentiated: `TrySendErr` లో `Full`, `Closed`; `SendErr` అన్ని receivers closed అని సూచిస్తుంది, `SendTimeoutErr` లో `Timeout`, `Closed`; `TryRecvErr` లో `Empty`, `Closed`; `RecvErr` అన్ని senders closed అని సూచిస్తుంది, `RecvTimeoutErr` లో `Timeout`, `Closed`. send failure errors లన్నీ `into_inner` ద్వారా message ని reclaim చేయవచ్చు.

## పనితీరు అంచనా వివరాలు

${ ./bench/detail.md }
