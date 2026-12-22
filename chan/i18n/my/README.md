# hio_chan

hio ၏ channel library: lock-free queue kernel တစ်ခုတည်းဖြင့် blocking endpoint နှင့် async endpoint နှစ်မျိုးလုံးကို အတူတကွ ပေးအပ်သည်။

Channel အသစ် ဖန်တီးချိန်တွင် static kind ကို ဆုံးဖြတ်ပြီး endpoint များကို zero-copy ဖြင့် လမ်းကြောင်း ပြောင်းနိုင်သည်။ Suspension နှင့် wakeup ၏ wait node များကို future သို့မဟုတ် caller ၏ stack frame တွင် pin ချထားပြီး၊ ပုံမှန် send/recv တွင် heap memory မ allocate ပါ။

## စွမ်းဆောင်ရည် သုံးသပ်ခြင်း

${ ./bench.md }

## Core Features

- Stack-pinned wait node: `SingleWait` ကို channel kernel အတွင်း inline ပါပြီး၊`WaitNode` ကို `RecvFut`၊`SendFut` ၏ field အဖြစ် တိုက်ရိုက်သုံးသည်။Async suspension နှင့် blocking suspension တို့သည် state machine တစ်ခုတည်းကို အတူသုံးပြီး၊wait path တွင် boxing မရှိ။
- Static kind: `spsc`၊`mpsc`၊`mpmc` တို့သည် compile-time တွင် queue implementation၊producer/consumer arity နှင့် wait registry ကို ရွေးချယ်သည်။`Single` နှင့် `Multi` သည် handle များကို clone လုပ်နိုင်ခြင်းနှင့် cross-thread share လုပ်နိုင်ခြင်းကို အမှတ်အသားပြသည်။
- Blocking နှင့် async endpoint များ၏ interoperability: construction combination ၄ မျိုးဖြင့် blocking send/recv၊async send/recv နှင့် hybrid send/recv ကို ခြုံငုံသည်။`into_async`၊`into_blocking` သည် kernel ownership ကို တိုက်ရိုက် move လုပ်ပြီး data မ duplicate သည်။
- Single atomic read-modify-write ၏ one-shot channel: `oneshot` သည် sender နှင့် receiver ၏ exit flag များဖြင့် kernel ownership ကို ဆုံးဖြတ်ပြီး၊ပြီးမြောက်သော round တွင် receiver ဘက်တွင် atomic operation မရှိ။`OneshotPool` သည် kernel များကို reuse လုပ်၍ allocation ထပ်ထပ် မပြုလုပ်ရအောင် လုပ်သည်။
- Close broadcast: `NullQueue` သည် message မသယ်ဆောင်ဘဲ sender အားလုံး close ဖြစ်ကြောင်းသာ broadcast လုပ်သည်။`CloseHandle` သည် clone လုပ်နိုင်ပြီး၊handle နောက်ဆုံး release ဖြစ်သောအခါ သို့မဟုတ် `close` ကို explicit ဖြင့် ချက်ချင်းခေါ်သည့်အခါ receiver ကို wake လုပ်သည်။
- Compact wait group: `WaitGroup` သည် wait bit၊guard count နှင့် owner count တို့ကို 64-bit atomic word တစ်ခုတည်းထဲတွင် pack လုပ်ထားပြီး၊`guard` နှင့် guard destruction တစ်ခုစီတွင် atomic update တစ်ကြိမ်သာ လုပ်သည်။`InlineWaitGroup` ကို တိုက်ရိုက် embed လုပ်နိုင်သည်။
- ရွာရင်းအခြေခံ: `Select` သည် bitmap များဖြင့် channel ၆၄ ခုအထိ၏ ရောက်ရှိမှုစဖြစ်မှုများကို မှတ်တမ်းတင်ပြီး၊ ကျော်လွန်လျှင် လိုအပ်သည့် overflow word များကို ဆက်တဲက်ကာ blocking နှင့် async စောင့်ဆိုင်းမှုကို အားပြုသည်။ active slot များ တစ်သားတည်းဖြစ်လျှင် အရုံလုံး scan ကို monomorphized function တစ်ခုတည်းထဲတွင် ပြီးစေသည်။ `TypedSelect` သည် signature တွင် receiver type ကို အတိအကျသတ်မှတ်ပြီး၊ runtime တွင် `Select` ၏ အရိုးလှည့်ရွာရင်း အတူတူအတိုင်း လမ်းကြောင်းလိုက်ကာ၊ type parameter များဖြင့် compile-time တွင် အမျိုးမတူ receiver များကို ပယ်ဖျက်သည်။ `Multiplex` သည် channel တစ်ခုချင်းစီ၏ weight အရ isomorphic channel များကို ချွေတာသည်။
- Same-thread channel: `*_local_async` သည် `!Send` endpoint များကို return လုပ်ပြီး၊compiler က endpoint နှစ်ဖက်လုံး same thread တင် ထားသေချာစေကာ kernel သည် cross-core wakeup fence အားလုံးကို disable လုပ်သည်။
- ပလက်ဖောင်းနှင့် အရွယ်အစားအလိုက် နိုးဆော်ရေးပရိုတိုကောကို ရွေးချယ်ခြင်း- ချိတ်ဆက်မှုကြား အစွန်းအဖျားများ ဖန်တီးရာတွင် `barrier::light_barrier_free()` နှင့် အရွယ်အစားအလိုက် ပရိုတိုကောကို ဆုံးဖြတ်သည်။ Linux တွင် အရှိန်မြှင့်ထားသော `membarrier` ကို မှတ်ပုံတင်ထားပြီး၊ Windows တွင် အရွယ်အစားကြီးမားသော ချိတ်ဆက်မှုအစွန်းအဖျားများနှင့် အကန့်အသတ်မရှိသော ချိတ်ဆက်မှုအစွန်းအဖျားများသည် "အပူလမ်းကြောင်းတွင် ဟာ့ဒ်ဝဲဖန်းစ်မရှိ + ရပ်တည်ဘေးတစ်ဖက်တွင် ပရိုဆက်စ်အဆင့် တစ်ကြိမ်သက်သာ်ဖ်" အဆင်မညီပရိုတိုကောကို အသုံးပြုသည်။ အရွယ်အစားငယ် (`cap <= ASYNC_SC_MAX_BOUND`၊ 256) နှင့် အခြားပလက်ဖောင်းများတွင်မူ အဆင်ညီ SC ကို ဆက်လက်ထိန်းသိမ်းထားသည်။ `shared::async_sc_bounded` ကို ကြည့်ပါ။
- Optional runtime integration: `rt` ကို enable လုပ်ပါက same-core wakeup ကို 0-atomic LIFO queue တွင် enqueue လုပ်ပြီး၊timeout များကို 4KB timer wheel ဖြင့် reuse လုပ်ကာ 1Hz hook ဖြင့် segmented queue ၏ idle block များကို reclaim လုပ်သည်။

## Feature Gates

- မူလတည်ဆောက်မှု (လက္ခဏာမပါခြင်း)- ချန်နယ်၊ ပိတ်ဆို့ခြင်းနှင့် အဆက်မပြတ် ချိတ်ဆက်မှုအစွန်းအဖျားများ၊ လမ်းကြောင်းရွေးချယ်ခြင်း၊ စောင့်ဆိုင်းရေးအဖွဲ့များ၊ တစ်ကြိမ်သုံး ချန်နယ်များနှင့် ပိတ်သိမ်းရေး ထုတ်လွှင့်ခြင်း
- `rt` (မူလမဟုတ်သော)- [hio_exec](https://docs.rs/hio_exec) ကို ထည့်သွင်းသည်။ အဆက်မပြတ် ချိတ်ဆက်မှုအစွန်းအဖျားများတွင် `send_timeout`၊ `recv_timeout` နှင့် `select_timeout_async`၊ `recv_timeout_async`၊ `bind_ui_wake`၊ `register_reclaim`၊ `TrimSpare` နှင့် UI နိုးဆော်ရေးတံခါးတို့ကို ထည့်သွင်းသည်
- `spin-stats` (မူလမဟုတ်သော)- ချိတ်ဆက်မှုအလိုက် ရွေးချယ်သူရေတွက်ကိန်းများ (`spin_stat::Stats`၊ `take` နှင့် `record_*`) နှင့် `hio_queue/spin-stats` ကို ပို့ဆောင်သည်။ လမ်းကြောင်းရွေးချယ်သည်က ချိတ်ဆက်မှုအလိုက် စလော့စစ်ဆေးမှုအကြိမ်ရေကို မှတ်တမ်းတင်သည်။ မူလအခြေအနေတွင် ပိတ်ထားပါက ရေတွက်မှုကုန်ကျစရိတ်သည် သုညဖြစ်သည်

`rt` module မှာ `pub(crate)` ဖြစ်ပြီး ပြင်ပသို့ မဖော်ပြပါ။ အသုံးပြုလုပ်ပြီးသည့်အခါ crate root အားဖြင့် `TrimSpare` ဟောင်းသီးသန့် export လုပ်ပြီး၊ UI wake gate ကို `ui_wake` module နှင့် `ChanUiGate` မှ export လုပ်သည်။

Async endpoint များသည် `rt` ကို မမူတည်ပါ: `send`၊`recv` များသည် zero-boxed future များကို ထုတ်လုပ်ပြီး၊`send_with_timer`၊`recv_with_timer` များသည် timing future မည်သည့်မျိုးမဆိုကို accept လုပ်သည်။

## File Layout

- `src/lib.rs`: module declaration များ၊endpoint နှင့် error type re-export များ၊နှင့် `BlockTx`၊`BlockRx`၊`AsyncTxOp`၊`AsyncRxOp` unified trait များ။
- `src/error.rs`: channel operation နှင့် timeout error type များ။
- `src/block_tx.rs`: blocking sender `Tx`၊`MTx` နှင့် `WeakTx`။
- `src/block_rx.rs`: blocking receiver `Rx`၊`MRx`၊`WeakRx` နှင့် iterator view များ။
- `src/async_tx.rs`: async sender `AsyncTx`၊`MAsyncTx` နှင့် zero-boxed send future `SendFut`။
- `src/async_rx.rs`: async receiver `AsyncRx`၊`MAsyncRx` နှင့် zero-boxed receive future `RecvFut`။
- `src/local.rs`: same-thread endpoint များ `LocalTx`၊`LocalRx` နှင့် `!Send` future များ `LocalSendFut`၊`LocalRecvFut`။
- `src/spsc.rs`: single-producer single-constructor၊နှင့် `Ring`၊`One`၊`Seg` kind alias များ။
- `src/mpsc.rs`- ထုတ်လုပ်သူများစွာ၊ စားသုံးသူတစ်ဦး ဖန်တီးသူ၊ နှင့် `Ring`၊ `One`၊ `Seg`၊ `SegFifo`၊ `Null` အမျိုးအစားအခေါ်အဝေါ်များ။
- `src/mpmc.rs`- ထုတ်လုပ်သူများစွာ၊ စားသုံးသူများစွာ ဖန်တီးသူ၊ နှင့် `Ring`၊ `One`၊ `Seg`၊ `SegFifo`၊ `Null` အမျိုးအစားအခေါ်အဝေါ်များ။
- `src/flavor.rs`: `Flavor`၊`FlavorMp`၊`FlavorMc`၊`FlavorSelect`၊`Single`၊`Multi` static kind definition များ။
- `src/shared.rs`: `ChanShared` kernel၊128-byte cache line ဖြင့် queue နှင့် cold reference count ကို isolate လုပ်ထားသည်။
- `src/wait/`: wait registry `WaitReg`, blocking node `BlockNode`, future တွင် fixed လုပ်နိုင်သည့် async node `WaitNode` နှင့် inline `SingleWait`။
- `src/wait_multi.rs`：စောင့်ကြပ်သူများ registry `MultiWait`။
- `src/select/`: `Select`၊ `SelectMode`၊ `SelectToken` နှင့် `SelectRx`၊ async entry နှင့် slot implementation ပါဝင်သည်။
- `src/typed.rs` တွင် `Select` ၏ တစ်သားတည်း type shell ဖြစ်သော `TypedSelect` နှင့် `TypedToken` များရှိပြီး၊ type parameter များဖြင့် compile-time တွင် receiver ကို အတိအကျသတ်မှတ်သည်။
- `src/sel_state.rs`: `Select` နှင့် `Multiplex` ၏ shared lock-free arrival bitmap နှင့် wait state။
- `src/mux.rs`: weighted batch drain `Multiplex`၊`Mux` နှင့် `DEFAULT_WEIGHT`။
- `src/oneshot.rs`: one-shot channel `OneshotTx`၊`OneshotRx` နှင့် kernel pool `OneshotPool`။
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` နှင့် `CloseHandle`။
- `src/wg.rs`: `WaitGroup`၊`InlineWaitGroup` နှင့် `WaitGuard`။
- `src/stream.rs`: timing race helper နှင့် reusable `AsyncStream`၊`AsyncSink` polling state။
- `src/rt.rs`: `rt` feature အောက် private module၊ `TrimSpare` နှင့် idle block reclaim hook ပေးသည်၊ crate root မှ `TrimSpare` ဟောင်းသီးသန့် export ပြီး။
- `src/ui_wake.rs` ခ်က်တွင် `rt` ဂုဏ်သတ္တိအောက်ရှိ UI ဘက်တစ်ဖက်သတ် နိုးဆော်မှု `ChanUiGate` ဖြစ်ပြီး [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) ၏ `SleepGate` ကို ပြန်လည်အသုံးပြုထားသည်။
- `src/spin_stat.rs`- `spin-stats` လက္ခဏာအောက်ရှိ ချိတ်ဆက်မှုအလိုက် ရွေးချယ်သူရေတွက်မှုမော်ဂျူး (`Stats`၊ `take` နှင့် `record_*`)။
- `examples/basic.rs`: blocking select နှင့် blocking-to-async ၏ complete demo။
- `examples/typed_select.rs`：တူညီသောအမျိုးစား channel `TypedSelect` ၏ block select သရုပ်ပြ။
- `examples/mem_audit.rs`: idle channel များ၏ resident memory ကို count လုပ်ပြီး၊construction ဖြစ်ပြီးနောက်၊single send ဖြစ်ပြီးနောက်၊drain ဖြစ်ပြီးနောက်ဟူ၍ allocation event ၃ မျိုးကို report လုပ်သည်။

## အသုံးပြုပုံနှင့် interface

အောက်ပါ complete example သည် `examples/basic.rs` နှင့် ကိုက်ညီသည်:

```rust
//! Mixed blocking နှင့် async hio_chan၊Select routing နှင့် rt timeout များကို သရဆင်ပြသည်။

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
  // ၁။ Blocking MPSC နှင့် cross-OS-thread multi-channel Select။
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

  // ၂။ Blocking producer -> async hio_exec receiver၊4KB timer wheel timeout ဖြင့်။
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

Demo output သည် line ၂ တန်း ထုတ်သည်: `blocking select received: ["alpha", "beta"]` (producer thread ၂ ခု၏ order အပေါ်မူတည်သည်) နှင့် `hybrid async value: 42`။အပိုင်း ၂ မျိုးတွင် `rt` feature ကို enable လုပ်ရသည်။

### Constructors

`hio_chan::spsc`၊`mpsc`၊`mpmc` တိုင်းသည် အောက်ပါ function များကို export လုပ်သည်:

- `bounded_block(cap)`: bounded ring၊blocking sender နှင့် blocking receiver။
- `bounded_async(cap)`: bounded ring၊async sender နှင့် async receiver။
- `bounded_block_async(cap)`: bounded ring၊blocking sender နှင့် async receiver။
- `bounded_async_block(cap)`: bounded ring၊async sender နှင့် blocking receiver။
- `one_block()`、`one_async()`：စွမ်းအင် ၁ လွှဲအပ် queue။
- `unbounded_block()`、`unbounded_async()`：အကန့်အသတ်မရှိ segmented queue။
- `unbounded_block_fifo()`၊`unbounded_async_fifo()`: unbounded segmented queue ၏ global FIFO variant (`SegFifo`)၊ticket number ဖြင့် producer အားလုံး နှင့် thread handle move ဖြစ်ပြီးနောက် reception order ကို အာမခံသည်။Producer များစုံအတွက် ticket line တစ်ခုတည်းကို share လုပ်ရသည့် ကုန်စရိတ်ဖြင့်။`mpmc` နှင့် `mpsc` နှစ်ခုစလုံးတွင် ရရှိနိုင်သည်။
- `bounded_local_async(cap)`၊`one_local_async()`၊`unbounded_local_async()`: `spsc` နှင့် `mpsc` ၏ same-thread channel များ၊`LocalTx` နှင့် `LocalRx` ကို return လုပ်သည်။
- `mpsc` နှင့် `mpmc` တွင် `null_block()`၊`null_async()` တို့လည်း ရှိသည်: close broadcast channel များ၊`CloseHandle` နှင့် receiver ကို return လုပ်သည်။
- `build(flavor)`၊ `build_sc(flavor, rx_sc, tx_sc)` နှင့် `new::<F, S, R>()`: custom `Flavor` မှ endpoint တည်ဆောက်သည်; `build_sc` သည် နှစ်ဖက် wakeup protocol ကို သတ်မှတ်လိုက်သည်။

constructor သည် endpoint pair alias များ return လုပ်သည်: `BlockPair<F>`၊ `AsyncPair<F>`၊ `BlockAsyncPair<F>` နှင့် `AsyncBlockPair<F>`; `spsc` နှင့် `mpsc` တွင် ထပ်တူ thread `LocalPair<F>` ရှိသည်။

`mpsc::unbounded_block()`၊`mpsc::unbounded_async()` နှင့် `mpsc::unbounded_local_async()` တွင် `Seg` သည် producer thread အလိုက် shard လုပ်ထားသော unbounded queue ဖြစ်သည်: same producer thread အတွင်း send များသည် strict FIFO ဖြစ်ပြီး၊producer မတူညီကြကုန်လျှင် order guarantee မရှိ။Sharding သည် thread အလိုက်ဖြစ်ပြီး sender handle အလိုက်မဟုတ်သဖြင့်၊`MTx`၊`MAsyncTx` handle တစ်ခုကို thread ဂဲသို့ move လုပ်ပါက၊ထို handle ၏ prior messages များသည် thread အသစ်မှ ပေးပို့သော messages များထက် နောက်မှ ရရှိနိုင်သည်။Cross-thread move ဖြစ်ပြီးနောက် single-handle order ကို ထိန်းသိမ်းလိုပါက ထို handle ကို thread တစ်ခုတည်းတွင် fixed ထား၍ send လုပ်ပါ သို့မဟုတ် send များကို အตัวเอง sync လုပ်ပါ။

Global order လိုအပ်ပါက `mpsc::unbounded_block_fifo()` သို့မဟုတ် `mpsc::unbounded_async_fifo()` (`SegFifo`) ကို သုံးပါ: single ticket chain ကို ထိန်းသိမ်းထားပြီး၊receiver သည် producer အားလုံး၏ messages များကို send order အလိုက် မြင်ရသည်။Handle cross-thread move တွင် order မပျက်ရသည်။ကုန်စရိတ်မှာ producer များစုံအတွက် message တစ်ခုစီတွင် ticket cache line တစ်ခုတည်းကို contend လုပ်ရပြီး၊producer အရေအတွက် တက်သလို throughput က ပြိုကျသည်။Throughput အရ အရေးကြီးပြီး thread အတွင်း order သာ လိုအပ်လျှင် default `Seg` ကို သုံးပါ။

`mpmc::unbounded_block()`၊`mpmc::unbounded_async()` တွင် `Seg` သည် producer thread အလိုက် shard လုပ်ထားသည်: ၁၆ independent `MpmcSeg` lane များသည် producer များစုံနှင့် consumer များစုံကို တစ်ခုချင်းစီ handle လုပ်ပြီး၊consumers သည် lane များအကြား round-robin scan လုပ်သည်။Same producer thread အတွင်း FIFO ဖြစ်ပြီး၊producer မတူညီကြကုန်လျှင် order မရှိ။Handle cross-thread move ၏ သက်ရောက်မှုသည် `mpsc` နှင့် တူသည်။Single-handle cross-thread order သို့မဟုတ် global ticket order လိုအပ်ပါက `mpmc::unbounded_block_fifo()`၊`mpmc::unbounded_async_fifo()` (`SegFifo`) ကို သုံးပါ။Single `tail`/`head` chain သို့ ပြန်သွားပြီး၊thread အားလုံးသည် ticket line တစ်ခုတည်းကို contend လုပ်ရသည့် ကုန်စရိတ်ဖြင့်။

Default `Seg` နှစ်ခုလုံးတွင် ၁၆ lane များကို demand အလိုက် install လုပ်ပြီး၊lane ငှက်လက်တွင် spare block ၁/၂ များသာ cache လုပ်ထားသည်။Idle channel သည် ~1.2 KB (MPSC) နှင့် ~0.9 KB (MPMC) resident memory သုံးသည်။Single-lane `SegFifo` သည် ~2.0 KB နှင့် ~1.4 KB (`u64` payload) ဖြစ်သည်။အသုံးမပြုသော lane များတွင် message block မ allocate ပါ။Producer lane တစ်ခု၏ initial send တွင် shell install လုပ်ပြီး initial block ကို allocate လုပ်သည် (`u64` တွင် shell 512 bytes၊block 2072/1024 bytes)။Consumers သည် `used` bitmap ဖြင့် scan လုပ်ပြီး၊single producer သည် high-numbered lane တွင် ကျရောက်ပါက lane တစ်ခုတည်းသာ probe လုပ်သည်။Channel များစပြီး sending thread များနည်းလျှင် `Ring` သို့မဟုတ် `SegFifo` ကို priority တွင်ထားပါ။

### Blocking Endpoints

`Tx`၊ `MTx` မှာ `try_send`၊ `send`၊ `send_timeout`၊ `send_batch` နှင့် `send_batch_vec` ပေးသည်; `Rx`၊ `MRx` မှာ `try_recv`၊ `recv`၊ `recv_timeout`၊ `recv_batch`၊ `try_iter`၊ `iter` ပေးသည်။

နှစ်ဖက်လုံးတွင် `len`၊`cap`၊`is_empty`၊`is_full`၊`is_closed`၊`tx_cnt`၊`rx_cnt` status query များရှိပြီး၊`into_async` ဖြင့် async endpoint သို့ convert လုပ်နိုင်သည်။`MTx`၊`MRx` တွင် `downgrade` လုပ်၍ `WeakTx`၊`WeakRx` ကို ရရှိပြီး၊weak handle များသည် channel lifetime ကို မကြာစေပါ။

### Async Endpoints

`AsyncTx`၊ `MAsyncTx`၊ `AsyncRx`၊ `MAsyncRx` မှာ `try_send`၊ `send`၊ `try_recv`၊ `recv`၊ `try_send_batch`၊ `try_recv_batch` နှင့် `send_with_timer`၊ `recv_with_timer` ပေးသည်။ `rt` အသုံးပြုပြီးနောက် `send_timeout`၊ `recv_timeout`၊ `bind_ui_wake` နှင့် `register_reclaim` အပေါ်မကြာမီ ရှိသည်။ `MAsyncTx`၊ `MAsyncRx` ၏ `downgrade` မှ `WeakAsyncTx`၊ `WeakAsyncRx` ရသည်၊ weak handle သည် channel lifetime ကို မတိုးစေပါ။

`AsyncTx` နှင့် `AsyncRx` တို့သည် စောင့်ဆိုင်းသူတစ်ဦးသာရှိသော slot စာရင်းသွင်းမှုကို အသုံးပြုသည်။ `send`၊ `recv` နှင့် ၎င်းတို့၏ အချိန်တိုင်းတာမှုပုံစံများသည် `&mut self` ကို သီးသန့်ယူဆောင်သဖြင့် အဆင့်တစ်ခုတည်းတွင် pending future တစ်ခုတည်းသာ ရှိနိုင်သည်။ `MAsyncTx` နှင့် `MAsyncRx` တို့သည် စောင့်ဆိုင်းသူများစွာရှိသော စာရင်းသွင်းမှုကို အသုံးပြုပြီး `&self` ကိုသာ အသုံးပြုသဖြင့် တစ်ပြိုင်နက် စောင့်ဆိုင်းနိုင်သည်။

`AsyncStream` နှင့် `AsyncSink` တို့သည် တည်ဆောက်ရာတွင် `AsyncRx` နှင့် `AsyncTx` ကို အသီးသီး သီးသန့်ယူဆောင်ကာ (`new(&mut rx)`၊ `new(&mut tx)`)၊ poll ဝိုင်းတစ်ခုမှ နောက်တစ်ခုသို့ ဆက်လက်တည်ရှိနေသော future အခြေအနေကို သိမ်းဆည်းထားပြီး select ဝိုင်းက ထပ်တလဲလဲ poll လုပ်နိုင်စေသည်။

### thread တူ channel

နှစ်ဖက်လုံးကို same thread တွင် သုံးလျှင် wakeup protocol ၏ fence များသည် ကုန်စရိတ်သာ ဖြစ်သည်။`spsc::bounded_local_async`၊`mpsc::bounded_local_async` စသော constructor များသည် `LocalTx`၊`LocalRx` ကို return လုပ်ပြီး၊၎င်းတို့၏ `PhantomData<Rc<()>>` သည် endpoint များ နှင့် `send`၊`recv` များမှ ထွက်လာသော future များအားလုံးကို `!Send` ဖြစ်စေကာ，compiler သည် cross-thread move ကို reject လုပ်ပြီး，kernel သည် `sc_fence`၊`light_barrier` နှင့် parked-edge fence များကို skip လုပ်သည်။

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Same thread အတွင်း non-blocking send/recv ကို တိုက်ရိုက် လုပ်နိုင်ပြီး၊alternate လုပ်ပါက suspend မဖြစ်ပေ။
tx.try_send(1).expect("empty slot");
assert_eq!(rx.try_recv().expect("enqueued"), 1);

// Ring full ဖြစ်ပါက send future သည် wakeup ကို register လုပ်ပြီး၊same thread peer ၏ dequeue ကို စောင့်သည်။
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` သည် `try_send`၊`send`၊`try_send_batch` နှင့် status query များကို ပေးပြီး၊`LocalRx` သည် `try_recv`၊`recv`၊`try_recv_batch` နှင့် status query များကို ပေးသည်။`mpsc` ၏ `LocalTx` သည် same thread အတွင်း `clone` လုပ်နိုင်ပြီး၊`spsc` ၏ မ clone လုပ်နိုင်ပါ။

Same-thread endpoint များတွင် blocking send/recv၊`into_blocking`၊weak handle၊`Select` registration နှင့် `register_reclaim` မရှိ: ထို interface များသည် kernel ကို thread ဂဲသို့ hand လုပ်ခြင်း သို့မဟုတ် cross-thread boundary ကို ထည့်သွင်းခြင်း ဖြစ်ပြီး，fence-free premise နှင့် ဆန့်ကျင်မဲသည်။

### Wakeup Protocol

သရီးဒ်များကြားရှိ အဆင့်များတွင် Dekker ဘေးလမ်းကြောင်းကို ပိတ်ဆို့ရန် လမ်းကြောင်းနှစ်ခုရှိသည်။ တည်ဆောက်ရာတွင် ပလက်ဖောင်းနှင့် capacity အရ နှစ်မျိုးအနက် တစ်မျိုးကို ရွေးချယ်သည် (`shared::async_sc` / `shared::async_sc_bounded`။ ဟန့်တားသောအဆင့်နှင့် async အဆင့်တို့သည် တစ်ခုတည်းသော စည်းမျဉ်းကို လိုက်နာပြီး ရောစပ်တည်ဆောက်မှုတွင်သာ ဟန့်တားသောအဆင့်ကို asymmetric ဘက်တွင် သတ်မှတ်ထားသည်)：

- Asymmetric: hot path တွင် producer သည် `light_barrier` ကိုသာ လုပ်ပြီး，Linux တွင် `MEMBARRIER_CMD_PRIVATE_EXPEDITED`（သို့မဟုတ် Windows）register လုပ်ထားပါက，`compiler_fence` ဖြစ်ပြီး，message တစ်ခုလျှင် hardware fence သုည ဖြစ်သည်။Parked side တွင် process-level `heavy_barrier`（`SYS_membarrier` / `FlushProcessWriteBuffers`）တစ်ကြိမ် ကို လူကြေးရှာရသည်။
- Symmetric SC: နှစ်ဖက်လုံးသည် publish နှင့် probe အကြားတွင် `fence(SeqCst)` တစ်ကြိမ်စီ လုပ်ပြီး，message တစ်ခုလျှင် ~7.5 ns ဖြစ်သော်လည်း，parked side တွင် process-level flush မလိုတော့ပါ။

ဝက်ကွက်မဟုတ်တဲ့ ပုံစံမှာ မက်ဆေ့စ်တစ်ခုစီအတွက် fence နှစ်ခု ပိုချန်နိုင်ပြီး ကုန်ကျစရိတ်က တကယ် park လိုက်တဲ့အခါမှာသာ ရှိတယ်။ park နှုန်းနည်းတဲ့အခါ ပိုမြန်တယ် (throughput နယ်ပယ် −25% −44%)၊ ဒါပေမဲ့ park သိပ်နေတဲ့အခါမှာတော့ ၁.၅–၁.၆ ဆ ပြောင်းဖော်ပြီး နောက်ကျသွားတယ် (capacity 1 ping-pong ပုံစံ)။ ထို့ကြောင့် bounded endpoint များရဲ့ default မှာ `cap <= ASYNC_SC_MAX_BOUND` (၂၅၆) ဆိုရင် SC ကိုသုံး၊ `cap > 256` နဲ့ unbounded endpoint များဆိုရင် platform default asymmetric protocol ကိုသုံးတယ်။ `Multiplex` မှာတော့ stream တစ်ခုစီက ကိုယ့် capacity အရဘက်ရွေးတယ်။ `chan/rt_*_park` နယ်ပယ်တွေမှာ `_asym` နှိုင်းယှဉ်အတန်း ရှိပြီး၊ `chan/rt_*_b100` နယ်ပယ်တွေမှာ `_sc` နှိုင်းယှဉ်အတန်း ရှိတယ်၊ `./tool/benchGuard.js` က ဒီနှစ်ဘက်ရဲ့ median ratio နဲ့ ဒီစည်းမျဉ်းရဲ့ နှစ်ဘက်ကို ကာကွယ်ထားတယ်။

### Select Routing

`Select::new(mode)` သည် selector တစ်ခုကို ဖန်တီးပြီး `add` သည် `Result<usize, SelectError>` ကို ပြန်ပေးသည်။ အောင်မြင်ပါက slot နံပါတ်ကို ပါသယ်လာသည်။ `remove` သည် စာရင်းသွင်းမှုကို ဖျက်သိမ်းပြီး `active_cnt` သည် စာရင်းသွင်းထားသော channel အရေအတွက်ကို ဖော်ပြသည်။ receiver တစ်ခုတည်းသည် selector တစ်ခုတွင် slot တစ်ခုအထိသာ နေရာယူနိုင်ပြီး single-waiter (SPSC/MPSC) receiver တစ်ခုသည် တစ်ချိန်တည်းတွင် selector တစ်ခုတည်းနှင့်သာ ချိတ်ဆက်နိုင်သည်။ ဤကန့်သတ်ချက်များအနက် တစ်ခုခုကို ချိုးဖောက်ပါက `SelectError::AlreadySelected` ကို ပြန်ပေးပြီး မူလချိတ်ဆက်မှုမှာ မပြောင်းလဲဘဲ ကျန်ရှိနေသည်။ multi-waiter (MPMC) receiver တစ်ခုကို selector များစွာက မျှဝေနိုင်သည်။ selector တစ်ခုသည် `sel_state::SLOT_CAP` slot အထိသာ စာရင်းသွင်းနိုင်ပြီး ထိုအရေအတွက်ကို ကျော်လွန်ပါက `add` သည် `SelectError::Full` ကို ပြန်ပေးသည်။ ငြင်းပယ်ခံရသော `add` သည် readiness bitmap ကို မပြောင်းလဲစေဘဲ စာရင်းသွင်းမှုကုန်ကျစရိတ်သည် စာရင်းသွင်းထားပြီးသော channel အရေအတွက်နှင့် မဆိုင်ပေ။

Blocking wait များတွင် `try_select`，`select`，`select_timeout` သုံးပြီး，async wait များတွင် `select_async`，`select_with_timer` သုံးကာ，`select_timeout_async` သည် `rt` တွင် timer wheel ကို reuse လုပ်သည်။`SelectMode` ၏ `Rr`，`Rand`，`Bias` သည် channel များစုံ ပြင်ဆင်သင့်သောအခါ scan order ကို ဆုံးဖြတ်သည်။

`SelectToken::slot_idx` သည် slot index ကို ဖတ်ပြီး，`recv` သည် သက်ဆိုင်ရာ receiver မှ message ကို ချုပ်ယူသည်။Token သည် consume မလုပ်ဘဲ drop ဖြစ်ပါက pre-reserved slot ကို release လုပ်သည်။

`state` သည် selector နှင့် channel အသီးသီးက မျှဝေထားသော `sel_state::SelState` ကို ပြန်ပေးသည်။ selector ကိုယ်တိုင်သည် သရီးဒ်များကြား မမျှဝေထားသောကြောင့် အခြားသရီးဒ်များက ၎င်းကို အသုံးပြု၍ စောင့်ဆိုင်းနေသောအခြေအနေ (`is_waiting_sc`) ကို လေ့လာနိုင်သည်။

လက်ခံသူအမျိုးအစားများ တူညီပါက `TypedSelect` ကို အသုံးပြုနိုင်သည်- ၎င်းသည် လက်ဇာတ်တွင် လက်ခံသူအမျိုးအစားကို သတ်မှတ်ထားပြီး၊ အချိန်သွားရာတွင် `SelectMode::Rr` ကို အသုံးပြုသော `Select` ဖြစ်သည်။ စလော့၊ ဘစ်မြေပုံ၊ တူညီသောအမျိုးအစား စစ်ဆေးမှုနှင့် နိုးဆော်ရေးပရိုတိုကောတို့သည် လုံးဝတူညီသည်။ အမျိုးအစားပါရာမီတာသည် ဖွဲ့စည်းချိန်တွင် မတူညီသော လက်ခံသူများကို ပယ်ချရုံသာဖြစ်သည်။ အင်တာဖေ့စ်သည် `Select` နှင့် တူညီသည်- `add`၊ `remove`၊ `active_cnt`၊ `try_select`၊ `select`၊ `select_timeout`၊ `select_async`၊ `select_with_timer`၊ `rt` အောက်တွင် `select_timeout_async` လည်း ရှိသည်။ `TypedToken::slot_idx` သည် စလော့ကို ပေးပြီး `recv(&R)` သည် သတင်းကို ထုတ်ယူသည်။

အောက်ပါ demo သည် `examples/typed_select.rs` နှင့် ကိုက်ညီသည်:

```rust
//! တူညီသော channel အမျိုးအစားတွင် အမျိုးအစားသေသပ်ထားသော `TypedSelect` ကို အသုံးပြုပုံကို ပြသသည်။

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

`Multiplex::new()` ဖြင့် homogeneous multi-stream multiplexer ကို ဖန်တီးပြီး，`bounded_tx`،`bounded_tx_with_weight` များသည် sender များကို attach လုပ်ကာ `MTx` ကို return လုပ်သည်။Blocking drain တွင် `try_recv`،`recv`،`recv_timeout` သုံးပြီး،async drain တွင် `recv_async`，`recv_with_timer` သုံးကာ،`recv_timeout_async` သည် `rt` တွင် timer wheel ကို reuse လုပ်သည်။Channel ငှက်လက်တွင် round တစ်ခုလျှင် weight ၏ message များကို drain လုပ်ပြီး，`DEFAULT_WEIGHT` သည် 128 ဖြစ်သည်။

### တစ်ကြိမ်တည်း channel

`oneshot::channel()` သည် `(OneshotTx, OneshotRx)` ကို ပြန်ပေးသည်။ ပို့ဆောင်သူ `send(self, val)` ကို တစ်ကြိမ်သာ ခေါ်ဆိုနိုင်သည်။ လက်ခံသူသည် `try_recv`၊ `recv`၊ `recv_timeout` တို့ဖြင့် ပိတ်ဆို့စောင့်ဆိုင်းကာ ဖတ်ရှုနိုင်သည်။ `Future` အဖြစ် တိုက်ရိုက်အသုံးပြုနိုင်သကဲ့သို့ `recv_with_timer` ကို ခေါ်ဆို၍ အဆက်မပြတ် စောင့်ဆိုင်းနိုင်သည်။ `rt` ကို အသုံးပြုပါက `recv_timeout_async` နှင့် `bind_ui_wake` တို့ကိုလည်း ပံ့ပိုးသည်။

`OneshotPool::new(cap)` သည် kernel အများဆုံး `cap` ခုကို cache လုပ်ပြီး，`channel()` သည် ယူပြီး ပြီးသောအခါ ပြန်လှည့်ပေးကာ，နောက်အစီအမံများသည် cached kernel များကို priority တွင်ထားသည်။

### Close Broadcast

`mpsc::null_block()`،`mpsc::null_async()`،`mpmc::null_block()`，`mpmc::null_async()` များသည် `CloseHandle` နှင့် receiver ကို return လုပ်သည်။

`CloseHandle` ကို clone လုပ်နိုင်ပြီး၊ `tx_cnt` သည် ကျန်ရှိသေးသော handle အရေအတွက်ကို ပြန်ပေးသည်၊ `close` သည် လက်ရှိ handle ကို အလွှာရှင်းစွာ သုံးသွားသည်။ sender handle ၏ `is_closed` သည် receiver အားလုံး ထွက်သွားပြီး/မပြီးကို ဖော်ပြသည်။ နောက်ဆုံး handle ကို လွှတ်ပေးသောအခါ receiver ၏ `recv` သည် close error ဖြင့် ပြန်ပေးသည်။

### Wait Group

`WaitGroup::new`၊ `with_data`၊ `with_threshold` တို့ဖြင့် စောင့်ဆိုင်းရေးအဖွဲ့ကို ဖန်တီးသည်။ `guard` မှ `WaitGuard` ကို ဆင်းသက်ဖန်တီးပြီး၊ ကာကွယ်သူ ပျက်သုဉ်းရာတွင် ရေတွက်ချက်မှုကို တစ်ခုလျှော့သည်။ `set_threshold` ဖြင့် နိုးဆော်ရေးအဆင့်ကို အချိန်နှင့်အမျှ ပြောင်းလဲနိုင်သည်။ `cnt`၊ `is_ready`၊ `data`၊ `wait`၊ `wait_timeout`၊ `wait_async` တို့ဖြင့် စစ်ဆေးမှုနှင့် စောင့်ဆိုင်းမှုများကို ဆောင်ရွက်နိုင်သည်။ `rt` ကို အသုံးပြုပါက `bind_ui_wake` လည်း ရှိသည်။

`InlineWaitGroup` သည် const generic threshold ဖြင့် ပေးထားပြီး၊`add`၊`done`၊`done_many`၊`cnt`၊`is_ready`၊`wait`၊`wait_timeout` များကို ပေးသည်။ထိန်းချုပ်ရန် struct အတွင်း embed လုပ်နိုင်သည်။

### Memory Measurement

`examples/mem_audit.rs` သည် counting allocator ကို install လုပ်ပြီး၊channel ချက်စီအတွက် heap allocation event ၃ မျိုးကို တိတိကျကျ print လုပ်သည်: construction ပြီးနောက်၊message တစ်ခု send ပြီးနောက်၊နှင့် drain ပြီးနောက် ကျန်ရှိနေသော spare block များ။

```sh
cargo run -p hio_chan --example mem_audit
```

Inline portion များကို `size_of` ဖြင့် ခွဲထုတ် print လုပ်သည်။Bounded ring နှင့် message block များသည် heap portion အဓိကဖြစ်ပြီး၊handle များနှင့် shard lane array များသည် inline portion အဓိကဖြစ်သည်။

### ယှုပ်ချိုး operations နှင့် errors

`BlockTx`၊`BlockRx`၊`AsyncTxOp`၊`AsyncRxOp` များသည် generic code ကို endpoint အမျိုးအစား တစ်မျိုးအတွက် unified handle လုပ်နိုင်စေသည်။

Error များသည် operation အလိုက် သတ်မှတ်ထားသည်: `TrySendErr` တွင် `Full`၊`Closed` ရှိပြီး၊`SendErr` သည် receiver အားလုံး close ဖြစ်ကြောင်း ဖော်ပြသည်၊`SendTimeoutErr` တွင် `Timeout`၊`Closed` ရှိ၊`TryRecvErr` တွင် `Empty`၊`Closed` ရှိ၊`RecvErr` သည် sender အားလုံး close ဖြစ်ကြောင်း ဖော်ပြသည်၊`RecvTimeoutErr` တွင် `Timeout`၊`Closed` ရှိသည်။Send ဖြစ်မဝင်သည့် error များအားလုံးသည် `into_inner` ဖြင့် message ကို ပြန်ရယူနိုင်သည်။

## စွမ်းဆောင်ရည် သုံးသပ်ခြင်း အသေးစိတ်

${ ./bench/detail.md }
