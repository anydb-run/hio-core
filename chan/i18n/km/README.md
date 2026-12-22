# hio_chan

គណ្ដងបងបំពូងរបស់ hio: ក្នុងស្នូរជួរ lock-free តែមួយ ផ្តល់ endpoint blocking និង endpoint async ក្នុងពេលតែមួយ។

ឆានែលកំណត់ប្រភេទស្តាទិចនៅពេលបង្កើត ចុងអាចប្តូរទិសដោយរាល់ការចម្លងសូន្យ។ អ្នករង់ចាំសម្រាប់បន្ទុះ និងភ្ញេងត្រូវបានកំណត់នៅ future ឬ stack frame នៃអ្នកបណ្តេញ ការផ្ញើ និងទទួលធម្មតាមិនចែកចាយ memory ក្នុង heap ទេ។

## ការវាយតម្លៃប្រសិទ្ធភាព

${ ./bench.md }

## លក្ខណៈសកម្ម

- អ្នករង់ចាំកំណត់នៅ stack៖ `SingleWait` ត្រូវបាន inline នៅក្នុង kernel នៃឆានែល `WaitNode` ជាវាលផ្ទាល់នៃ `RecvFut` និង `SendFut` បន្ទុះដោយ async និងបន្ទុះដោយ blocking ប្រើរួម state machine តែមួយ ផ្លូវរង់ចាំមិន boxing ទេ។
- ប្រភេទ static: `spsc` `mpsc` `mpmc` ជ្រើសរើសការបញ្ចេញជួរ កម្រិត producer និង consumer ព្រមទាំង wait registry នៅ compile-time; `Single` និង `Multi` កំណត់ថា handle អាច clone និង share cross-thread បានឬអត់។
- Endpoint blocking និង async អាច convert គ្នា: ការរៀបចំ 4 ប្រភេទ គ្របដណ្តាល blocking send/recv  async send/recv និង mixed send/recv; `into_async` និង `into_blocking` ផ្លាស់ប្តូរ ownership ក្នុងស្នូរផ្ទាល់ មិន copy ទិន្នន័យ។
- បងបំពូង one-shot ដោយ atomic read-modify-write តែម្តង: `oneshot` ប្រើ exit flag របស់ sender និង receiver ដើម្បីកំណត់ ownership ក្នុងស្នូរ រាវដែលបានសម្រេចគ្មាន atomic op នៅ phía receiver; `OneshotPool` ប្រើវិញ k្នុងស្នូរ ដើម្បីជៀសវាងការ alloc ដោយស្ទួន។
- ព្រួញ close: `NullQueue` មិនដឹកជញ្ជូន message គ្រាន់តែព្រួញថា sender ទាំងអស់បាន close; `CloseHandle` អាច clone បាន ពេល handle ចុងក្រោយ release ឬ `close` ជាមួយក៏ wakeup receiver។
- ក្រុមរង់ចាំ compact: `WaitGroup` បិទ bind wait bit  guard count និង owner count ទៅ atomic word 64-bit តែមួយ `guard` និង guard destructor រៀងៗខ្លួន atomic update ម្តង; `InlineWaitGroup` អាច inline បានផ្ទាល់។
- ភាពដើមនៃការជ្រើសរើសផ្លូវ៖ `Select` ប្រើវីតម៉សរសេរកម្មវិធីព្រឹត្តិការណ៍មកដល់ឆានែលច្រើនបំផុត 64 ហើយពេលលើស គឺតម្រូវឱ្យភ្ជាប់ពាក្យលើសតាមតម្រូវការ គាំទ្រទាំងការទប់ស្កាត់ និងការរង់ចាំមិនសំបុត្រ។ បើជញ្ជក់សកម្មមានប្រភេទដូចគ្នា នោះការស្កេនរាងកម្មពេញបញ្ចប់នៅក្នុងអនុវិទ្យាមួយស្ថានភាព។ `TypedSelect` កក់ប្រភេទចុងទទួលក្នុងហត្ថលេខា ពេលដំណើរការឆ្លងកាត់ការជ្រើសរើសផ្លូវបង្វិលដូច `Select` គ្រាន់តែប្រើប៉ារ៉ាម៉ែត្រប្រភេទបដិសេធដុងទទួលខុសប្រភេទនៅពេលបង្រួម។ `Multiplex` ទូសម្អាតឆានែលរចនាសម្ព័ន្ធតូចគ្នាតាមទម្ងន់ក្នុងមួយឆានែល។
- បងបំពូង same-thread: `*_local_async` ត្រឡប់ endpoint `!Send` compiler ធានាថា ទាំងសងខាងនៅក្នុង thread តែមួយ ក្នុងស្នូរដូច្នេះបិទ cross-core wakeup fence ទាំងអស់។
- ជ្រើសរើសពិធីការភ្ញាក់ដោយផ្អែកលើវេទិកា និងសមត្ថភាព៖ នៅពេលបង្កើតចុងបញ្ចប់ឆ្លងថ្នេរ ពិធីការត្រូវកំណត់តាម `barrier::light_barrier_free()` និងសមត្ថភាព។ Linux បានចុះបញ្ជី `membarrier` សម្រាប់បង្កើនល្បឿន រីឯលើ Windows ចុងបញ្ចប់ដែលមានសមត្ថភាពធំ និងគ្មានដែនកំណត់ប្រើពិធីការអសមមាត្រ «ផ្លូវក្តៅគ្មានរន្ធគោលរឹង + ការធ្វើបច្ចុប្បន្នភាពកម្រិតដំណើរការម្តងតែមួយនៅផ្នែកខាង» ខណៈដែលសមត្ថភាពតូច (`cap <= ASYNC_SC_MAX_BOUND` 256) និងវេទិកាផ្សេងទៀតរក្សា SC សមមាត្រ មើល `shared::async_sc_bounded`។
- ការរួមបញ្ចូល runtime ជា option: បើ activate `rt` ហើយ same-core wakeup ដាក់ queue ដោយ 0 atomic LIFO ពេល out ប្រើវិញ 4KB timer wheel ព្រមទាំង 1Hz hook ប្រើវិញ idle block នៃ segmented queue។

## Feature gate

- ការបង្កើតស្តង់ដារ (គ្មានលក្ខណៈពិសេស)៖ ឆានែល ចុងបញ្ចប់បិទខ្ទប់ និងអសមកាល ការជ្រើសផ្លូវ ក្រុមរង់ចាំ ឆានែលប្រើម្តងតែមួយ និងការផ្សាយបិទ
- `rt` (មិនមែនស្តង់ដារ)៖ បន្ថែម [hio_exec](https://docs.rs/hio_exec)；បន្ថែម `send_timeout` និង `recv_timeout` សម្រាប់ចុងបញ្ចប់អសមកាល ព្រមទាំង `select_timeout_async`、`recv_timeout_async`、`bind_ui_wake`、`register_reclaim`、`TrimSpare` និងទ្វារភ្ញាក់ UI
- `spin-stats` (មិនមែនស្តង់ដារ)៖ កាត់ត្បូងជ្រើសរើសប្រចាំថ្នេរ (`spin_stat::Stats`、`take` និង `record_*`) ហើយបញ្ជូនទៅ `hio_queue/spin-stats`；អ្នកជ្រើសផ្លូវកត់ត្រាចំនួនលើកដែលបានស្វែងរកស្លតតាមថ្នេរ；នៅពេលបិទជាស្តង់ដារ ចំណាយលើការរាប់គឺសូន្យ

ម៉ូឌុល `rt` ខ្លួនជា `pub(crate)` មិនបង្ហាញខាងក្រៅ; បើកហើយ export តាម root របស់ crate គឺ `TrimSpare` បង្អែក wake UI export តាម ម៉ូឌុល `ui_wake` ជាមួយ `ChanUiGate`។

Endpoint async មិនអាស្រ័យលើ `rt`: `send` `recv` បង្កើត zero-box future `send_with_timer` `recv_with_timer` ទទួល timer future គ្រប់ប្រភេទ។

## រៀបចំ file

- `src/lib.rs`: module declaration endpoint និង error type re-export ព្រមទាំង `BlockTx` `BlockRx` `AsyncTxOp` `AsyncRxOp` unified trait។
- `src/error.rs`: បងបំពូង operation និង timeout error type។
- `src/block_tx.rs`: blocking sender `Tx` `MTx` និង `WeakTx`។
- `src/block_rx.rs`: blocking receiver `Rx` `MRx` `WeakRx` និង iterator view។
- `src/async_tx.rs`: async sender `AsyncTx` `MAsyncTx` និង zero-box send future `SendFut`។
- `src/async_rx.rs`: async receiver `AsyncRx` `MAsyncRx` និង zero-box recv future `RecvFut`។
- `src/local.rs`: same-thread endpoint `LocalTx` `LocalRx` និង `!Send` future `LocalSendFut` `LocalRecvFut`។
- `src/spsc.rs`: single producer single consumer កំណត់ ព្រមទាំង `Ring` `One` `Seg` flavor alias។
- `src/mpsc.rs`៖ ក្បាលការបង្កើតប្រភពច្រើន-អ្នកទទួលមួយ ព្រមទាំងឈ្មោះហៅក្រៅ
- `src/mpmc.rs`៖ កុងស្ត្រក អ្នកផលិតច្រើន អ្នកទទួលច្រើន ព្រមទាំង អាល៊ីអាស ប្រភេទ `Ring` `One` `Seg` `SegFifo` `Null` ។
- `src/flavor.rs`: កំណត់ `Flavor` `FlavorMp` `FlavorMc` `FlavorSelect` `Single` `Multi` static flavor។
- `src/shared.rs`: ក្នុងស្នូរ `ChanShared` ប្រើ 128-byte cache line ដាច់ queue និង cold ref count។
- `src/wait/`: តារាងកត់ពេឈរ `WaitReg` ឆ្នេររាំងស្ទះ `BlockNode` ឆ្នេរ async ដែលអាចរក្សានៅពេលអនាគត `WaitNode` ជាមួយ `SingleWait` inline។
- `src/wait_multi.rs`៖ registry សម្រាប់អ្នករង់ចាំច្រើន `MultiWait`។
- `src/select/`: `Select` `SelectMode` `SelectToken` ជាមួយ `SelectRx` រួមមានចំណុចចូល async ជាមួយការប្រើប្រាស់រន្ធ។
- `src/typed.rs`៖ ស្បត្តិប្រភេទដូចគ្នា `TypedSelect` និង `TypedToken` របស់ `Select` ប្រើប៉ារ៉ាម៉ែត្រប្រភេទកក់ចុងទទួលនៅពេលបង្រួម។
- `src/sel_state.rs`: lock-free arrival bitmap និង wait state ដែល `Select` និង `Multiplex` ប្រើរួម។
- `src/mux.rs`: weighted batch drain `Multiplex` `Mux` និង `DEFAULT_WEIGHT`។
- `src/oneshot.rs`: one-shot បងបំពូង `OneshotTx` `OneshotRx` និង kernel pool `OneshotPool`។
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` និង `CloseHandle`។
- `src/wg.rs`: `WaitGroup` `InlineWaitGroup` និង `WaitGuard`។
- `src/stream.rs`: timer race helper និង reusable poll state សម្រាប់ `AsyncStream` `AsyncSink`។
- `src/rt.rs`: ម៉ូឌុលឯកជនក្រោម feature `rt` ផ្តល់ `TrimSpare` ជាមួយ hook សម្រាប់យកឡើងវិញ block ទទេ export តាម root របស់ crate គឺ `TrimSpare` ប៉ុណ្ណោះ។
- `src/ui_wake.rs`៖ `ChanUiGate` ជាច្រកភ្ញាក់ផ្អើល UI តែមួយទិស (single-edge) ក្រោមលក្ខណៈ `rt` ដោយយក `SleepGate` ពី [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) មកប្រើឡើងវិញ។
- `src/spin_stat.rs`៖ ម៉ូឌុល ការរាប់ អ្នកជ្រើសរើស កម្រិតថ្ម ក្រោម លក្ខណៈ `spin-stats` (ធាតុ `Stats` `take` និង `record_*`) ។
- `examples/basic.rs`: ការ demo ពេញលេញសម្រាប់ blocking routing និង blocking → async conversion។
- `examples/typed_select.rs`: ការ demo blocking routing ជាមួយ `TypedSelect` សម្រាប់ same-type បងបំពូង។
- `examples/mem_audit.rs`: សរុប idle បងបំពូង resident memory រាយការណ៍ allocation event 3 ចំណុច: build  single send និង drain ក្រោយ។

## ការប្រើ និង interface

ឧទាហរណ៍ពេញលេញខាងក្រោម ត្រូវនឹង `examples/basic.rs`:

```rust
//! ការ demo hio_chan ដែល mix blocking និង async Select routing ព្រមទាំង rt timeout។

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
  // 1. Blocking MPSC និង multi-channel Select ដែល cross OS thread។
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

  // 2. អ្នកផលិត blocking -> អ្នកទទួល hio_exec async ប្រើ timeout រ៉ាវណាពេលវេលា 4KB។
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

ការ demo បញ្ចុះ 2 ជួរ: `blocking select received: ["alpha", "beta"]` (ទម្លាប់ពឹងលើ producer 2 threads មួយ) និង `hybrid async value: 42`។ ជួរទី 2 ត្រូវ activate `rt` feature។

### Constructor

`hio_chan::spsc` `mpsc` `mpmc` រៀងៗខ្លួន export function ខាងក្រោម:

- `bounded_block(cap)`: bounded ring blocking sender និង blocking receiver។
- `bounded_async(cap)`: bounded ring async sender និង async receiver។
- `bounded_block_async(cap)`: bounded ring blocking sender និង async receiver។
- `bounded_async_block(cap)`: bounded ring async sender និង blocking receiver។
- `one_block()` `one_async()`: handoff queue ដែល capacity 1។
- `unbounded_block()` និង `unbounded_async()`៖ បញ្ជីចែកដាសគ្មានដែនកំណត់។
- `unbounded_block_fifo()` `unbounded_async_fifo()`: global FIFO variant នៃ unbounded segmented queue (`SegFifo`) តាម ticket number ធានាទម្លាប់ទទួល ទាំង cross ទាំង producer និង handle ដែល move cross-thread តម្លៃជា ពេល multi-producer share មួយ ticket line។ `mpmc` និង `mpsc` ទាំងពីរ provide។
- `bounded_local_async(cap)` `one_local_async()` `unbounded_local_async()`: same-thread បងបំពូងសម្រាប់ `spsc` និង `mpsc` ត្រឡប់ `LocalTx` និង `LocalRx`។
- `mpsc` និង `mpmc` មិនពិបាក `null_block()` `null_async()`: close broadcast បងបំពូង ត្រឡប់ `CloseHandle` និង receiver។
- `build(flavor)` `build_sc(flavor, rx_sc, tx_sc)` ជាមួយ `new::<F, S, R>()`: សង់ endpoint ពី `Flavor` កំណត់ខ្លួន; `build_sc` កម្ចី wake protocol ចំណុងទាំងពីរ។

Constructor ត្រឡប់ alias គូ endpoint: `BlockPair<F>` `AsyncPair<F>` `BlockAsyncPair<F>` ជាមួយ `AsyncBlockPair<F>`; `spsc` ជាមួយ `mpsc` មាន `LocalPair<F>` ក្នុង thread តែមួយផង។

`Seg` នៃ `mpsc::unbounded_block()` `mpsc::unbounded_async()` និង `mpsc::unbounded_local_async()` ជា unbounded queue ដែល split តាម producer thread: send នៅក្នុង producer thread តែមួយ ជា strict FIFO ឯ producer ផ្សេងគ្នាមិនមាន order ធានា។ Split ពឹងលើ thread មិនមែន send handle ដូច្នេះ ពេល move `MTx` `MAsyncTx` handle ទៅ thread ផ្សេង message ពីមុនរបស់ handle នោះ អាចឈានដល់យក្លជា message ដែល thread ថ្មី send បើត្រូវ order តាម handle តែមួយ ខណៈ cross-thread move ទេ សូម pin handle នៅ thread តែមួយ send ឬ sync send ខ្លួនឯង។

បើត្រូវ global order ប្តូរទៅ `mpsc::unbounded_block_fifo()` ឬ `mpsc::unbounded_async_fifo()` (`SegFifo`): វា preserve មួយ ticket chain receiver មើល message ពី producer ទាំងអស់ តាម send order handle cross-thread move ក៏មិន disorder តម្លៃជា multi-producer គ្រប់ message ត្រូវ contend មួយ ticket cache line throughput ធ្លាក់ តាម producer ច្រើន បើ throughput ជា លក្ខណៈ ហើយពឹងលើ thread តែមួយ order ប្រើ default `Seg`។

`Seg` នៃ `mpmc::unbounded_block()` `mpmc::unbounded_async()` ក៏ split តាម producer thread ដែរ: ធុង 16 `MpmcSeg` ដាច់ដោយឡែក គ្រប់ ធុង ដោះស្រង់ multi producer និង multi consumer consumer រួសរង់ rotation scan រវាងធុង។ នៅក្នុង producer thread តែមួយ ជា FIFO ឯ producer ផ្សេងគ្នា គ្មាន order; handle cross-thread move ប៉ះពាល់ដូច `mpsc`។ បើត្រូវ single-handle cross-thread order ឬ global ticket order ប្តូរទៅ `mpmc::unbounded_block_fifo()` `mpmc::unbounded_async_fifo()` (`SegFifo`) វា return ទៅ single `tail`/`head` chain តម្លៃជា គ្រប់ thread contend មួយ ticket line។

16 lane នៃ default `Seg` ទាំង 2 install តាមតម្រូវការ គ្រប់ lane cache 1/2 spare block បងបំពូងទទេ resident ប្រហែល 1.2 KB (MPSC) និង 0.9 KB (MPMC) single-lane `SegFifo` ប្រហែល 2.0 KB និង 1.4 KB (`u64` payload)។ Lane មិនប្រើ មិន alloc message block គ្រប់ producer lane ដំបូង ពេល send ទើប install ខ្នង ហើយ alloc block ដំបូង (ខ្នង 512 បៃ block 2072/1024 បៃ ក្រោម `u64`) consumer scan តាម `used` bitmap producer តែមួយ drop នៅ high-number lane ក៏ probe តែមួយ។ បងបំពូងច្រើន send thread តិច ជា `Ring` ឬ `SegFifo`។

### Blocking endpoint

`Tx` `MTx` ផ្តល់ `try_send` `send` `send_timeout` `send_batch` ជាមួយ `send_batch_vec`; `Rx` `MRx` ផ្តល់ `try_recv` `recv` `recv_timeout` `recv_batch` `try_iter` `iter`។

ទាំង 2 ផ្តល់ `len` `cap` `is_empty` `is_full` `is_closed` `tx_cnt` `rx_cnt` ស្ថានភាព ប្រសួន `into_async` convert ទៅ async endpoint។ `downgrade` នៃ `MTx` `MRx` បាន `WeakTx` `WeakRx` weak handle មិន extend បងបំពូង យូរ។

### Async endpoint

`AsyncTx` `MAsyncTx` `AsyncRx` `MAsyncRx` ផ្តល់ `try_send` `send` `try_recv` `recv` `try_send_batch` `try_recv_batch` ជាមួយ `send_with_timer` `recv_with_timer`។ បើក `rt` ហើយមាន `send_timeout` `recv_timeout` `bind_ui_wake` ជាមួយ `register_reclaim` ផង។ `downgrade` របស់ `MAsyncTx` `MAsyncRx` បាន `WeakAsyncTx` `WeakAsyncRx` weak handle មិនពង្រីកអាយុជីវិត channel។

`AsyncTx` និង `AsyncRx` ប្រើបញ្ជីចុះឈ្មោះស្លុតរង់ចាំតែមួយ; `send`, `recv` និងកំណែវាស់វេលារបស់វា ខ្ចី `&mut self` ដោយផ្តាច់មុខ ដូច្នេះចុងបញ្ចប់តែមួយអាចមាន future កំពុងផ្អាកតែមួយគត់; `MAsyncTx` និង `MAsyncRx` ប្រើបញ្ជីចុះឈ្មោះអ្នករង់ចាំច្រើន ហើយនៅតែប្រើ `&self` ដែលអាចរង់ចាំទាំងស្របគ្នាបាន។

`AsyncStream` និង `AsyncSink` ខ្ចី `AsyncRx` និង `AsyncTx` ដោយផ្តាច់មុខនៅពេលបង្កើត (`new(&mut rx)`, `new(&mut tx)`) ដើម្បីរក្សាទុកស្ថានភាព future ឆ្លងកាត់វគ្គ polling ហើយឱ្យវដ្ត select បន្ត polling ដើម្បីទទួលនិងផ្ញើ។

### Same-thread បងបំពូង

ពេល 2 សងខាង ប្រើក្នុង thread តែមួយ fence នៃ wakeup protocol គ្រាន់ជា cost ប៉ុណ្ណោះ។ Constructor ដូច `spsc::bounded_local_async` `mpsc::bounded_local_async` ត្រឡប់ `LocalTx` `LocalRx` ដែល `PhantomData<Rc<()>>` ធ្វើឱ្យ endpoint និង future ពី `send` `recv` ទាំងអស់ជា `!Send` compiler reject cross-thread move ក្នុងស្នូរ skip `sc_fence` `light_barrier` និង park-side fence។

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// ក្នុង thread តែមួយ អាច send/recv non-blocking ផ្ទាល់ ពេល alternate មិន park។
tx.try_send(1).expect("មានទីទំនង");
assert_eq!(rx.try_recv().expect("បាន queue"), 1);

// ពេល ring ពេញ send future register wakeup រង់ចាំ counterpart នៅ thread តែមួយ dequeue។
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ផ្តល់ `try_send` `send` `try_send_batch` និង state query `LocalRx` ផ្តល់ `try_recv` `recv` `try_recv_batch` និង state query។ `LocalTx` នៃ `mpsc` អាច `clone` ក្នុង thread តែមួយ `spsc` មិន clone បាន។

Same-thread endpoint មិនផ្តល់ blocking send/recv `into_blocking` weak handle `Select` registration និង `register_reclaim`: មេកានិចទាំងនេះ ឱ្យ k្នុងស្នូរ cross-thread ឬ introduce cross-thread ព្រំដែន ជា conflict ជាមួយ fence-free គោលការណ៍។

### Wakeup protocol

ចុងបញ្ចប់ឆ្លងថ្នេរមានផ្លូវពីរសម្រាប់បិទបាត Dekker; នៅពេលបង្កើត នឹងជ្រើសមួយក្នុងចំណោមពីរតាមវេទិកានិងសមត្ថភាព (`shared::async_sc` / `shared::async_sc_bounded`; ចុងបញ្ចប់បិទខ្ទប់និងចុងបញ្ចប់អស៊ីនគ្រោងអនុវត្តតាមច្បាប់តែមួយ ហើយមានតែការបង្កើតលាយបញ្ចូលប៉ុណ្ណោះដែលកំណត់ចុងបញ្ចប់បិទខ្ទប់ជាផ្នែកអសមមាត្រ)៖

- Asymmetric: hot path លើ producer ធ្វើតែ `light_barrier` ពេល Linux បាន register `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ឬ Windows) វាជា `compiler_fence` គឺ zero hardware fence ក្នុង message; park side បង់ ម្តង process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`)។
- Symmetric SC: 2 សងខាង រវាង publish និង probe ធ្វើ `fence(SeqCst)` រៀងៗម្តង ក្នុង message ប្រហែល 7.5 ns ប៉ុន្តែ park មិនត្រូវ process-level refresh។

គំរូអស៊ីម៉េទ្រីកកាត់បន្ថយ fence បានពីរក្នុងរាល់សារមួយ ថ្លៃត្រឹមពេល park ពិតប្រាកដ។ ពេលអត្រា park ទាប វាលឿនជាង (សេនារីយ៉ូ throughput −25% −44%) ប៉ុន្តែពេល park ដាច់ខេណ្ឌ វាចាស់ជាង 1.5–1.6 ដង (រូបរង់ ping-pong capacity 1)។ ដូច្នេះ តម្លៃដេហ្វក់ស្តង់របស់ endpoint ដែលមានដែនកំណត់គឺ៖ `cap <= ASYNC_SC_MAX_BOUND` (256) ប្រើ SC ហើយ `cap > 256` ព្រមទាំង endpoint គ្មានដែនកំណត់ ប្រើប្រូតូកូលអស៊ីម៉េទ្រីកដេហ្វក់ស្តង់របស់ platform; `Multiplex` ជ្រើសខាងតាម capacity របស់ខ្លួនសម្រាប់រាល់ stream មួយ។ សេនារី `chan/rt_*_park` មានជួរប្រៀបធៀប `_asym` ហើយសេនារី `chan/rt_*_b100` មានជួរប្រៀបធៀប `_sc` ដែល `./tool/benchGuard.js` ប្រើ median ratio របស់ពួកវា ការពារចុងទាំងសងខាងនៃតម្លៃនេះ។

### Routing

`Select::new(mode)` បង្កើតកាត់ត្បូងរើស; `add` ត្រឡប់ `Result<usize, SelectError>` ដែលនៅពេលជោគជ័យនឹងផ្ទុកលេខស្លុត; `remove` លុបចោលការចុះបញ្ជី ខណៈ `active_cnt` រាប់ចំនួនឆានែលដែលបានចុះបញ្ជី។ ចុងបញ្ចប់ទទួលតែមួយអាចកាន់កាប់ស្លុតតែមួយក្នុងកាត់ត្បូងរើសប៉ុណ្ណោះ; ចុងបញ្ចប់ទទួលប្រភេទអ្នករង់ចាំតែមួយ (SPSC/MPSC) អាចភ្ជាប់នឹងកាត់ត្បូងរើសតែមួយគត់ក្នុងពេលតែមួយ; បើរំលោភលក្ខខណ្ឌណាមួយ នឹងត្រឡប់ `SelectError::AlreadySelected` ហើយការភ្ជាប់ដែលមានស្រាប់នឹងមិនផ្លាស់ប្តូរ។ ចុងបញ្ចប់ទទួលប្រភេទអ្នករង់ចាំច្រើន (MPMC) អាចត្រូវបានចែករំលែកដោយកាត់ត្បូងរើសជាច្រើន។ កាត់ត្បូងរើសអាចចុះបញ្ជីស្លុតបានច្រើនបំផុត `sel_state::SLOT_CAP` ដុំ; បើលើសពីនេះ `add` នឹងត្រឡប់ `SelectError::Full`; `add` ដែលត្រូវបានបដិសេធមិនផ្លាស់ប្តូរ bitmap ដែលបានត្រៀមរួចទេ ហើយចំណាយលើការចុះបញ្ជីមិនអាស្រ័យលើចំនួនឆានែលដែលបានចុះបញ្ជីរួចទេ។

Blocking wait ប្រើ `try_select` `select` `select_timeout`; async wait ប្រើ `select_async` `select_with_timer` `select_timeout_async` ក្នុង `rt` ប្រើវិញ timer wheel។ `SelectMode` របស់ `Rr` `Rand` `Bias` កំណត់ scan order ពេល multi-channel simultaneously ready។

`SelectToken::slot_idx` អាន slot number `recv` យ

`state` ត្រឡប់ `sel_state::SelState` ដែលកាត់ត្បូងរើសនិងឆានែលនីមួយៗចែករំលែកគ្នា; ថ្នេរផ្សេងអាចប្រើវាដើម្បីសង្កេតស្ថានភាពរង់ចាំ (`is_waiting_sc`) ព្រោះកាត់ត្បូងរើសខ្លួនឯងមិនឆ្លងថ្នេរទេ។

នៅពេលដែល ប្រភេទ អ្នកទទួល ច្រើន ដូចគ្នា អាច ប្រើ `TypedSelect` ៖ វា កំណត់ ប្រភេទ អ្នកទទួល នៅក្នុង សញ្ញាណ ហើយ នៅពេល ដំណើរការ វា គឺ គ្រាន់តែ `Select` ដែល ដើរតាម `SelectMode::Rr` ដែល កន្លែង ក្រិច ការស្កែន ប្រភេទ ដូចគ្នា និង ពិធីការ ជំរុញ ដំណើរការ ដូចគ្នា ទាំងស្រុង ។ ប៉ារ៉ាម៉ែត្រ ប្រភេទ គ្រាន់តែ បដិសេធ អ្នកទទួល ប្រភេទ ផ្សេង នៅ ដំណាក់កាល កំណត់។ ចំណុច ប្រទេស ដូច `Select` ៖ `add` `remove` `active_cnt` `try_select` `select` `select_timeout` `select_async` `select_with_timer` ក្រោម `rt` មាន `select_timeout_async` ផង។ `TypedToken::slot_idx` បង្ហាញ កន្លែង ឬ `recv(&R)` យក ពាក្យសារ។

ការ demo ខាងក្រោម ត្រូវនឹង `examples/typed_select.rs`:

```rust
//! បង្ហាញការប្រើ `TypedSelect` ដែលមានប្រភេទថេរលើឆានែលប្រភេទដូចគ្នា។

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

`Multiplex::new()` បង្កើត homogeneous multi-stream multiplexer `bounded_tx` `bounded_tx_with_weight` ភ្ជាប់ sender ហើយ ត្រឡប់ `MTx`។ Blocking drain ប្រើ `try_recv` `recv` `recv_timeout` async drain ប្រើ `recv_async` `recv_with_timer` `recv_timeout_async` ក្នុង `rt` ប្រើវិញ timer wheel។ គ្រប់ channel ក្នុងជុំ មួយ drain អតិបរមា weight ចំនួន message `DEFAULT_WEIGHT` គឺ 128។

### បងបំពូង one-shot

`oneshot::channel()` ត្រឡប់ `(OneshotTx, OneshotRx)` ។ ខ្សែ ផ្ញើ `send(self, val)` អាច ហៅ បាន តែ ម្តង ។ ខ្សែ ទទួល ប្រើ `try_recv` `recv` `recv_timeout` អាន ដោយ ទប់ ឬ អាច ប្រើ ដោយ ផ្ទាល់ ជា `Future` ឬ ហៅ `recv_with_timer` រង់ចាំ អសម្មតិ។ បន្ទាប់ពី បើក `rt` មាន `recv_timeout_async` និង `bind_ui_wake` ផង។

`OneshotPool::new(cap)` cache អតិបរមា `cap` ក្នុងស្នូរ `channel()` យក ហើយ ពេល រួច ត្រលប់វិញ ការ ចងើត បន្ទាប់ អាស្រ័យ cache ក្នុងស្នូរ ជាទី 1។

### Close broadcast

`mpsc::null_block()` `mpsc::null_async()` `mpmc::null_block()` `mpmc::null_async()` ត្រឡប់ `CloseHandle` និង receiver។

`CloseHandle` អាចចម្លងបាន; `tx_cnt` ត្រឡប់ចំនួន handle ដែលនៅសល់; `close` ប្រើ handle បច្ចុប្បន្នដោយច្បាស់លាស់; `is_closed` របស់ handle ផ្ញើនឹងរាយការណ៍ថាតើចុងបញ្ចប់ទទួលទាំងអស់បានចាកចេញហើយឬនៅ។ នៅពេល handle ចុងក្រោយត្រូវបានដោះលែង `recv` របស់ចុងបញ្ចប់ទទួលនឹងត្រឡប់កំហុសបិទ។

### Wait group

`WaitGroup::new` `with_data` `with_threshold` បង្កើត ក្រុម រង់ចាំ ។ `guard` បង្កើត `WaitGuard` នៅពេល ការ បំបែក ការ រាប់ ថយ មួយ ។ `set_threshold` កែប្រែ កម្រិត ជំរុញ ដំណើរការ ដោយ រស់ ។ `cnt` `is_ready` `data` `wait` `wait_timeout` `wait_async` ស្វែងរក និង រង់ចាំ ។ បន្ទាប់ពី បើក `rt` មាន `bind_ui_wake` ផង។

`InlineWaitGroup` កំណត់ threshold ដោយ const generic ផ្តល់ `add` `done` `done_many` `cnt` `is_ready` `wait` `wait_timeout` ខ្លួនឯង អាច inline នៅក្នុង struct។

### វាស់ memory

`examples/mem_audit.rs` ដំឡើង counting allocator បង្ហាញ 3 ព្រឹត្តមាន heap allocation ច្បាស់លាស់ ក្នុង channel រៀងៗ: ក្រោយ build ក្រោយ send message មួយ ហើយ spare block ដែលនៅរក្សា ក្រោយ drain។

```sh
cargo run -p hio_chan --example mem_audit
```

ផ្នែក inline បង្ហាញ ដាច់ដោយ `size_of` ផង។ Bounded ring និង message block ជា ផ្នែក heap ជាបុន្យ ដោយសែន និង sharded lane array ជា ផ្នែក inline ជាបុន្យ។

### ដើរហ្នាស់ និង error

`BlockTx` `BlockRx` `AsyncTxOp` `AsyncRxOp` ឱ្យ generic code ដើរហ្នាស same-type endpoint ដូចគ្នា។

Error បែងចែក តាម operation: `TrySendErr` មាន `Full` `Closed` `SendErr` មាន ថា receiver ទាំងអស់ closed `SendTimeoutErr` មាន `Timeout` `Closed` `TryRecvErr` មាន `Empty` `Closed` `RecvErr` មាន ថា sender ទាំងអស់ closed `RecvTimeoutErr` មាន `Timeout` `Closed`។ Error ដែល send មិនជោគជ័យ គ្រប់គេង អាច យក message ត្រឡប់វិញ ដោយ `into_inner`។

## ព័ត៌មានលម្អិតនៃការវាយតម្លៃសមត្ថភាព

${ ./bench/detail.md }
