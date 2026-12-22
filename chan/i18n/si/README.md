# hio_chan

hio චැනල් පුස්තකාලය: එකම lock-free රෝ kernel එකම blocking endpoints සහ async endpoints එකවරම සපයයි.

චැනල් එක create කළ විට static flavor නිර්ණය වේ; endpoints zero-copy දිශා මාරු කළ හැක. suspend සහ wake wait nodes future හෝ caller stack frame මත fixed; සාමාන්‍ය send/recv heap memory allocation නොකරයි.

## කාර්යක්ෂමතා ඇගයීම

${ ./bench.md }

## මූලික ලක්ෂණ

- Stack-fixed wait nodes: `SingleWait` චැනල් kernel එකේ inline, `WaitNode` `RecvFut`/`SendFut` හි direct field; async suspend සහ blocking suspend එකම state machine හරහා, wait path හි boxing නැත.
- Static flavors: `spsc`, `mpsc`, `mpmc` compile-time දී රෝ implementation, producer/consumer arity සහ wait registry තෝරාගනී; `Single`/`Multi` handle clone-able ද cross-thread share-able ද යන්න නිර්ණය කරයි.
- Blocking සහ async endpoints අන්යෝන්‍ය: නිර්මාණ සංයෝජන 4 blocking send/recv, async send/recv, hybrid send/recv cover කරයි; `into_async`, `into_blocking` kernel ownership transfer කරයි, දත්ත copy නොකරයි.
- Single atomic read-modify-write oneshot channel: `oneshot` sender/receiver individual exit flags මඟින් kernel ownership නිර්ණය; completed roundක receiver හි atomic ops නැත; `OneshotPool` kernel reuse කරයි allocation අනර්ථය වීම වළක්වා.
- Close broadcast: `NullQueue` messages carry නොකරයි, producer close සියල්ල complete වූ බව broadcast කරයි පමණයි; `CloseHandle` clone-able, final handle drop හෝ explicit `close` දී receiver wake කරයි.
- Compact wait group: `WaitGroup` wait bits, guard count, owner count එකම 64-bit atomic word එකේ pack කරයි; `guard` සහ guard destruct individual atomic update එකක්; `InlineWaitGroup` direct embed කර හැක.
- නාලිකා තේරීමේ මූලිකාංග: `Select` බිටු සිතියමක් භාවිතයෙන් නාලිකා 64ක් දක්වා පැමිණීමේ සිදුවීම් ලියාපදිංචි කරන අතර, එම සීමාව ඉක්මවූ විට අවශ්‍ය පරිදි ඕවර්ෆ්ලෝ වචන සම්බන්ධ කරයි; එය අවහිරකරණ සහ අසමකාලීන ප්‍රතීක්ෂාව සඳහා සහාය දක්වයි. සක්‍රීය ස්ලොට සියල්ල එකම වර්ගයේ වූ විට, සම්පූර්ණ වටයේ පරීක්ෂාව ඒකරූපී ශ්‍රිතයක් තුළ සිදු කෙරේ. `TypedSelect` අත්සන තුළ ලැබීමේ අන්තයේ වර්ගය ස්ථාවර කරන අතර, ධාවන වේලාවේදී `Select` හි එම රවුන්ඩ්-රොබින් තේරීමම භාවිත කරයි; වර්ග පරාමිතීන් භාවිත වන්නේ විවිධ වර්ගවල ලැබීමේ අන්ත සම්පාදන අවධියේදී ප්‍රතික්ෂේප කිරීමට පමණි. `Multiplex` නාලිකාවකට වෙන වෙනම ඇති බර ප්‍රමාණ අනුව සමජාතීය නාලිකා හිස් කරයි.
- Same-thread channels: `*_local_async` `!Send` endpoints return කරයි, compiler දෙව්ස්ම same thread එකේ රඳා සිටින බව guarantee කරයි, kernel එය මත cross-core wake fences සියල්ල off කරයි.
- වේදිකාව සහ ධාරිතාව අනුව අවදි කිරීමේ ප්‍රොටෝකෝලය තෝරන්න: තන්තු අතර අන්තිප්‍රාප්තයක් ගොඩනඟන විට `barrier::light_barrier_free()` සහ ධාරිතාව අනුව ප්‍රොටෝකෝලය තීරණය කෙරේ; Linux හි ත්වරණය සඳහා `membarrier` ලියාපදිංචි කර ඇත; Windows හි විශාල ධාරිතාව සහ සීමාවක් නැති අන්තිප්‍රාප්ත "උණුසුම් මාර්ගයේ ශුන්‍ය හාඩ්වේර බාධක + නිශ්චල පැත්තේ එක් ක්‍රියාවලි මට්ටම් පුනරාවර්තනය" ඇතුළත් අසමමිතික ප්‍රොටෝකෝලය භාවිතා කෙරේ; කුඩා ධාරිතාවක් (`cap <= ASYNC_SC_MAX_BOUND`, 256) සහ අනෙකුත් වේදිකා සඳහා සමමිතික SC පවත්වා ගෙන යනු ලැබේ; `shared::async_sc_bounded` බලන්න.
- Optional runtime integration: `rt` enable කළ විට, same-core wake 0-atomic LIFO enqueue, timeout 4KB timer wheel reuse, 1Hz hook segmented queue idle blocks reclaim කරයි.

## Feature gates

- පෙරනිමි ගොඩනැගීම (විශේෂාංග නැත): නාලිකා, අවහිර සහ අසමකාලීන අන්තිප්‍රාප්ත, මාර්ග තෝරාගැනීම, ප්‍රතීක්ෂා සමූහ, එක-වර නාලිකා සහ වසා දැමීමේ ප්‍රචාරණය
- `rt` (පෙරනිමි නොවේ): [hio_exec](https://docs.rs/hio_exec) හඳුන්වා දෙයි; අසමකාලීන අන්තිප්‍රාප්ත සඳහා `send_timeout`, `recv_timeout` එක් කරන අතර `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` සහ UI අවදි කිරීමේ දොරටුව ද එක් කරයි
- `spin-stats` (පෙරනිමි නොවේ): තන්තු-ස්ථානීය තෝරන්නා ගණන්කරු (`spin_stat::Stats`, `take` සහ `record_*`) සපයන අතර `hio_queue/spin-stats` ඉදිරිපත් කරයි; මාර්ග තෝරන්නා තන්තු අනුව ස්ලොට් සෝදිසි ගණන සටහන් කරයි; පෙරනිමියෙන් වහා ඇති විට ගණන් කිරීමේ වියදම ශුන්‍යයි

`rt` ඒකකය මොහු `pub(crate)` වන අතර පිටතට නොපෙන්වයි; විවූ වූ පසු crate මූලය හරහා `TrimSpare` පමණක් අගයනය කරයි, UI ධාවන ද්වාරය `ui_wake` ඒකකය හා `ChanUiGate` හරහා අගයනය වේ.

Async endpoints `rt` depend නොකරයි: `send`, `recv` zero-boxing futures generate, `send_with_timer`, `recv_with_timer` arbitrary timer futures accept කරයි.

## File layout

- `src/lib.rs`: module declarations, endpoint & error type re-exports, සහ `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` unified traits.
- `src/error.rs`：චානල් ක්‍රියාකාරකම් සහ වේග මාන්දු දෝෂ වර්ග.
- `src/block_tx.rs`: blocking sender `Tx`, `MTx` සහ `WeakTx`.
- `src/block_rx.rs`: blocking receiver `Rx`, `MRx`, `WeakRx` සහ iterator views.
- `src/async_tx.rs`: async sender `AsyncTx`, `MAsyncTx` සහ zero-boxing send future `SendFut`.
- `src/async_rx.rs`: async receiver `AsyncRx`, `MAsyncRx` සහ zero-boxing recv future `RecvFut`.
- `src/local.rs`: same-thread endpoints `LocalTx`, `LocalRx` සහ `!Send` futures `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer constructors, සහ `Ring`, `One`, `Seg` flavor aliases.
- `src/mpsc.rs`: බහු-නිෂ්පාදක-එක-උපභෝගක ගොඩනැගුම්කරු, සහ `Ring`, `One`, `Seg`, `SegFifo`, `Null` වර්ග විකල්ප නාම.
- `src/mpmc.rs`: බහු-නිෂ්පාදක-බහු-උපභෝගක ගොඩනැගුම්කරු, සහ `Ring`, `One`, `Seg`, `SegFifo`, `Null` වර්ග විකල්ප නාම.
- `src/flavor.rs`：`Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` ස්ථිතික වර්ග අර්ථ දැක්වීම්.
- `src/shared.rs`: `ChanShared` kernel, 128-byte cache line මඟින් queue & cold ref-counts isolate කරයි.
- `src/wait/`: බලාපොරොත්තු පටිපුරාව `WaitReg`, අවහිරකරණ සන්දිය `BlockNode`, අනාගතයට බැඳිය හැකි අසමමිතික සන්දිය `WaitNode` සහ inline `SingleWait`.
- `src/wait_multi.rs`：බහු ඉන්නැව් ලියාපදිංචි පුවරුව `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` සහ `SelectRx`, අසමමිතික ප්‍රවේශය සහ ස්ලොට් ක්‍රියාකාරිත්වය ඇතුළත්.
- `src/typed.rs`: `Select` හි ඒකවර්ගීය වර්ග ආවරණ වන `TypedSelect` සහ `TypedToken`, වර්ග පරාමිතීන් මගින් සම්පාදන අවධියේදී ලැබීමේ අන්තය ස්ථාවර කරයි.
- `src/sel_state.rs`: `Select` සහ `Multiplex` shared lock-free arrival bitmap & wait state.
- `src/mux.rs`: weighted batch drain `Multiplex`, `Mux` සහ `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: oneshot channel `OneshotTx`, `OneshotRx` සහ kernel pool `OneshotPool`.
- `src/null.rs`: zero-buffer close broadcast queue `NullQueue` සහ `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` සහ `WaitGuard`.
- `src/stream.rs`: timer race helpers සහ reusable `AsyncStream`, `AsyncSink` poll state.
- `src/rt.rs`: `rt` විශේෂත්වය යටතේ අභ්‍යන්තර ඒකකය, `TrimSpare` සහ හිස් බ්ලොක් ප්‍රතිෂ්ඨාපන ඉදිමුළු සපයයි, crate මූලය හරහා `TrimSpare` පමණක් අගයනය කරයි.
- `src/ui_wake.rs`：`rt` ලක්ෂණය යටතේ එක්පාර්ශ්වික අගය UI අවදි-කරු `ChanUiGate`, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) හි `SleepGate` යළි භාවිත කරයි.
- `src/spin_stat.rs`：`spin-stats` අංගය යටතේ ත්‍රිථ-ස්ථානීය තේරීම්කරු ගණන්කිරීමේ මොඩියුලය (`Stats`, `take` සහ `record_*`).
- `examples/basic.rs`: blocking select සහ blocking-to-async complete demonstration.
- `examples/typed_select.rs`：එකම ආකෘති චානල් `TypedSelect` සඳහා අගුලුගැටීම් තෝරා ගැනීම පෙන්වීම.
- `examples/mem_audit.rs`: idle channel resident memory count, construct, single-send & drain-පසු allocation events 3-item report.

## භාවිතය සහ අභ්‍යන්තර

පහත complete example `examples/basic.rs` ට අදාළ:

```rust
//! hio_chan blocking & async hybrid, Select routing සහ rt timeout demonstrations.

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
  // 1. Blocking MPSC සහ cross-OS-thread multi-channel Select.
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

  // 2. Blocking producer -> async hio_exec receiver, 4KB timer wheel timeout සමඟ.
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

Demonstration output lines 2: `blocking select received: ["alpha", "beta"]` (order depends on two producer threads sequence) සහ `hybrid async value: 42`. Second section `rt` feature enable කරිය යුතුය.

### Constructors

`hio_chan::spsc`, `mpsc`, `mpmc` එකින් එක පහත ක්‍රියාකාරීන් නිපදවයි:

- `bounded_block(cap)`：සීමා ඇති වළල්ල, අගුලුගැටීම් යවන්නා සහ අගුලුගැටීම් ලබන්නා.
- `bounded_async(cap)`：සීමා ඇති වළල්ල, අසමකාලීය යවන්නා සහ අසමකාලීය ලබන්නා.
- `bounded_block_async(cap)`：සීමා ඇති වළල්ල, අගුලුගැටීම් යවන්නා සහ අසමකාලීය ලබන්නා.
- `bounded_async_block(cap)`：සීමා ඇති වළල්ල, අසමකාලීය යවන්නා සහ අගුලුගැටීම් ලබන්නා.
- `one_block()`, `one_async()`：ධාරිතාව 1 හුවමාරු කෝ.
- `unbounded_block()`, `unbounded_async()`：සීමාව අඩි නොතිබෙන ඛණ්ඩිත කෝ.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: unbounded segmented queue global FIFO variants (`SegFifo`), ticket-number guarantee cross-all-producers සහ handle cross-thread move after still receive order, cost multi-producers share one ticket line. `mpmc` සහ `mpsc` දෙකම provide කරයි.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` සහ `mpsc` same-thread channels, `LocalTx` සහ `LocalRx` return කරයි.
- `mpsc` සහ `mpmc` අමතරව `null_block()`, `null_async()`: close broadcast channels, `CloseHandle` සහ receiver return කරයි.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` සහ `new::<F, S, R>()`: ස්වයංචිත `Flavor` එකකින් අග්‍රය ගොඩනගයි; `build_sc` දෙපාර්ශ්ව ධාවන ප්‍රෝටොකෝලය අනිවාර්ය කරයි.

නිර්මාපක අග්‍ර යුගල අහුම් දායි: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` සහ `AsyncBlockPair<F>`; `spsc` සහ `mpsc` තවද එකම තන්තුවේ `LocalPair<F>` ද ඇත.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` සහ `mpsc::unbounded_local_async()` හි `Seg` producer thread-based unbounded queues: same producer thread එක send strict FIFO, different producers අතර order guarantee නැත. Partition thread-based handle නොවේ, එබැවින් `MTx`, `MAsyncTx` handle එකක් different thread එකකට move කළ පසු, handle එකට අයත් previous messages new thread messages පසු receive විය හැක. Cross-thread move after still single-handle order maintain කළ යුතු නම්, handle එකක් single thread එකේ send කරන්න, හෝ send සාමාන්‍ය sync කරන්න.

Global order අවශ්‍ය නම් `mpsc::unbounded_block_fifo()` හෝ `mpsc::unbounded_async_fifo()` (`SegFifo`) භාවිතා කරන්න: single ticket chain preserve කරයි, receiver send-order මත සියලු producers messages දකී, handle cross-thread move වුවත් order වෙන නැත; cost multi-producers per message same ticket cache line contest, throughput producer count සමඟ reduce වේ. Throughput priority & single-thread order-only rely දී default `Seg` භාවිතා කරන්න.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` හි `Seg` ද producer thread-based: independent `MpmcSeg` lanes 16, individual lanes multi-producers & multi-consumers handle, consumers lanes අතර round-robin scan. Same producer thread එක FIFO, different producers අතර unordered; handle cross-thread move effect `mpsc` සමාන. Single-handle cross-thread order හෝ global ticket order අවශ්‍ය නම් `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) භාවිතා කරන්න, single `tail`/`head` chain back, cost සියලු threads same ticket line contest.

Two default `Seg` lanes 16 on-demand install, lane එකක spare blocks 1/2 cache only, empty channel resident ~1.2 KB (MPSC) සහ 0.9 KB (MPMC), single-lane `SegFifo` ~2.0 KB සහ 1.4 KB (`u64` payload). Unused lanes message blocks නොallocate, lane එක send first විට shell install කර first block allocate (`u64` shell 512 bytes, block 2072/1024 bytes); consumers `used` bitmap scan, single producer high-number lane එකක ගියත් lane එකක් මිස නොසොයයි. Channels බහු, send threads අල්ප විට `Ring` හෝ `SegFifo` prioritize කරන්න.

### Blocking endpoints

`Tx`, `MTx` `try_send`, `send`, `send_timeout`, `send_batch` සහ `send_batch_vec` සපයයි; `Rx`, `MRx` `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` සපයයි.

දෙව්ස්ම `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` status queries, `into_async` async endpoint වලට convert. `MTx`, `MRx` හි `downgrade` `WeakTx`, `WeakRx` return කරයි, weak handles channel lifetime extend නොකරයි.

### Async endpoints

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` සහ `send_with_timer`, `recv_with_timer` සපයයි. `rt` විවූ වූ පසු තවද `send_timeout`, `recv_timeout`, `bind_ui_wake` සහ `register_reclaim` ඇත. `MAsyncTx`, `MAsyncRx` හි `downgrade` මගින් `WeakAsyncTx`, `WeakAsyncRx` ලැබේ, දුර්වල අත නාලිකා ජීවිත කාලය දිගු නොකරයි.

`AsyncTx`, `AsyncRx` එක් බලා සිටින ස්ලොට් ලේඛනයක් භාවිත කරයි; `send`, `recv` සහ ඒවායේ කාල මිනුම් විචලිතයන් `&mut self` අයිතිවශයෙන් උපයෝගී කරගනී, එබැවින් එකම අන්තයක එකවර එකක් පමණක් අත්හිටුවූ future තිබිය හැක; `MAsyncTx`, `MAsyncRx` බහු බලා සිටින්නන්ගේ ලේඛනයක් භාවිත කරන අතර තවමත් `&self` වන බැවින් සමකාලීනව බලා සිටිය හැක.

`AsyncStream`, `AsyncSink` ගොඩනැගීමේදී පිළිවෙළින් `AsyncRx`, `AsyncTx` අයිතිවශයෙන් උපයෝගී කරගනී (`new(&mut rx)`, `new(&mut tx)`); පුනරාවර්තී පරීක්ෂණ හරහා future තත්ත්වය සුරකින අතර, select සංචිතයට නැවත නැවත පරීක්ෂා කර ආදානය/ප්‍රතිදානය සිදු කිරීමට ඉඩ සලසයි.

### එකම තන්තුවේ චානල්

දෙව්ස්ම same thread use කරන විට, wake protocol fences cost පමණයි. `spsc::bounded_local_async`, `mpsc::bounded_local_async` සහ similar constructors `LocalTx`, `LocalRx` return කරයි, ඔවුගේ `PhantomData<Rc<()>>` endpoints සහ `send`, `recv` futures `!Send` වනවා, compiler cross-thread moves reject කරයි, kernel එය මත `sc_fence`, `light_barrier` සහ parked-edge fences skip කරයි.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Same thread within direct non-blocking send/recv, alternating නිතර suspend නොවේ.
tx.try_send(1).expect("space available");
assert_eq!(rx.try_recv().expect("enqueued"), 1);

// Ring full දී send future wake register කරයි, same-thread opposite deque wait කරයි.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` provide `try_send`, `send`, `try_send_batch` සහ status queries, `LocalRx` provide `try_recv`, `recv`, `try_recv_batch` සහ status queries. `mpsc` හි `LocalTx` same-thread within `clone` කර හැක, `spsc` හි clone-able නොවේ.

Same-thread endpoints blocking send/recv, `into_blocking`, weak handles, `Select` register සහ `register_reclaim` provide නොකරයි: මේ interfaces kernel different threads හට hand off හෝ cross-thread boundaries introduce කරයි, fence-free premise සමඟ conflict.

### Wake protocols

ත්‍රෙඩ් අතර අන්තයක් වහා දැමීමට Dekker දාර දෙකක් වසා දැමීමේ මාර්ග දෙකක් ඇත; ගොඩනැගීමේදී වේදිකාව සහ ධාරිතාව අනුව එකක් තෝරාගනී (`shared::async_sc` / `shared::async_sc_bounded`; බාධිත අන්ත සහ අසමකාලීන අන්ත එකම නීතිය අනුගමනය කරන අතර, මිශ්‍ර ගොඩනැගීමේදී පමණක් බාධිත අන්තය අසමමිතික පැත්තට ස්ථිර කරයි):

- Asymmetric: hot-path producers `light_barrier` only, Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` registered (හෝ Windows) විට එය `compiler_fence`, එනම් per-message zero hardware fences; parked-side single process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) pay කරයි.
- Symmetric SC: දෙව්ස්ම publish & probe අතර individual `fence(SeqCst)` execute කරයි, per-message ~7.5 ns, නමුත් parked process-level refresh අවශ්‍ය නැත.

අසමමිතික ක්‍රමය සටහනකට බාධක දෙකක් ඉතිරි කරයි; වියදම සැබෑ විවේනිතව පනවන විට පමණක් පවතී. විවේනිත අනුපාතය අඩු විට එය වේගවත්ව (throughput අවස්ථා −25% −44%), නමුත් විවේනිත ඝනාකාරතාව වැඩි විට 1.5–1.6 ගුණයකින් පසුපට ගනු ලැබේ (ධාරිතාව 1 පින්ග්-පොං්ග ආකාරය). එබැවින් සීමිත අවසානවල අවම අගය: `cap <= ASYNC_SC_MAX_BOUND` (256) SC හරහා යයි; `cap > 256` සහ සීමාවක් නොමැති අවසානවලට ප්‍රතිපාදන අවම අසමමිතික ප්‍රතිපත්තිය යයි; `Multiplex` ප්‍රවාහයකට එහිම ධාරිතාව අනුව දාරය තෝරාගනී. `chan/rt_*_park` අවස්ථා `_asym` සංසන්දන පේළි, `chan/rt_*_b100` අවස්ථා `_sc` සංසන්දන පේළි දක්වයි; `./tool/benchGuard.js` ඒවාගේ මධ්‍යන්‍ය අනුපාතයෙන් මෙම නියමයේ දෙපැත්ත ආරක්ෂා කරයි.

### Select

`Select::new(mode)` විසින් තේරීම්කරුවක් නිර්මාණය කරයි; `add` විසින් `Result<usize, SelectError>` ආපසු ලබා දෙන අතර, සාර්ථක වූ විට ස්ලොට් අංකය එහි ඇතුළත් වේ; `remove` විසින් ලියාපදිංචිය අවලංගු කරයි, `active_cnt` විසින් ලියාපදිංචි නාලිකා සංඛ්‍යාව ගණනය කරයි. එකම පිළිගැනීම් පැත්තකට තේරීම්කරුව තුළ වැඩිම වශයෙන් එක් ස්ලොට් එකක් පමණක් වෙන් කළ හැකි අතර, එක් බලා සිටින පැත්තක් (SPSC/MPSC) සහිත පිළිගැනීම් පැත්ත එකම වේලාවක එක් තේරීම්කරුවකට පමණක් බැඳිය හැක; මෙම සීමාවන්ගෙන් එකක්වත් උල්ලංඝනය කළහොත් `SelectError::AlreadySelected` ආපසු ලැබෙන අතර, පෙර බැඳීම වෙනස් නොවී පවතී. බලා සිටින පැත්ත් කිහිපයක් (MPMC) සහිත පිළිගැනීම් පැත්ත තේරීම්කරුවන් කිහිපයක් විසින් බෙදාගත හැකිය. තේරීම්කරුවකට වැඩිම වශයෙන් `sel_state::SLOT_CAP` ස්ලොට් ලියාපදිංචි කළ හැකි අතර, එය ඉක්මවා ගියහොත් `add` විසින් `SelectError::Full` ආපසු ලබා දේ; ප්‍රතික්ෂේප වූ `add` ක්‍රියාවලියෙන් සූදානම් බිටු සටහන වෙනස් නොවන අතර, ලියාපදිංචි කිරීමේ වියදම දැනටමත් ලියාපදිංචි කර ඇති නාලිකා සංඛ්‍යාව මත රඳා නොපවතී.

Blocking waits `try_select`, `select`, `select_timeout`; async waits `select_async`, `select_with_timer`, `select_timeout_async` `rt` දී timer wheel reuse. `SelectMode` හි `Rr`, `Rand`, `Bias` multi-channel simultaneous-ready scan order නිර්ණය කරයි.

`SelectToken::slot_idx` slot number read, `recv` corresponding receiver message take; token unconsumed destruct විට reserved slot release.

`state` විසින් තේරීම්කරුව සහ නාලිකා එකිනෙක සමඟ බෙදාගන්නා `sel_state::SelState` ආපසු ලබා දේ; තේරීම්කරුව තන්තු අතර බෙදාගත නොහැකි බැවින්, වෙනත් තන්තු විසින් එය භාවිතා කර බලා සිටින තත්ත්වය (`is_waiting_sc`) නිරීක්ෂණය කළ හැකිය.

ලැබුම්කරු වර්ග එකම වූ විට `TypedSelect` භාවිතා කළ හැක: එය ලක්ෂ්‍යනයේදී ලැබුම්කරු වර්ගය ස්ථිර කරන අතර, ධාවන කාලයේදී `SelectMode::Rr` හරහා ක්‍රියාත්මක වන `Select` වන අතර, ඉඩ, බිට් චිත්‍රය, එකම වර්ගයේ අඳුනුම් සහ හෙවීක්ස් ව්‍යාපාරිකය සම්පූර්ණයෙන්ම සමාන වේ; වර්ග පරාමිතිය සංස්කෘතික කාලයේදී වෙනස් වර්ගයේ ලැබුම්කරුවන් ප්‍රතික්ෂේප කිරීමට පමණක් වග බැඳේ. අතුරු මුහුණත `Select` සමඟ සමාන වේ: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, `rt` යටතේ අතිරේකව `select_timeout_async` ද ඇත. `TypedToken::slot_idx` ඉඩ දක්වන අතර, `recv(&R)` වාචකය ලබා ගනී.

පහත demonstration `examples/typed_select.rs` ට අදාළ:

```rust
//! එකම වර්ගයේ නාලිකා මත නියත වර්ගයක් සහිත `TypedSelect` භාවිතා කිරීම පෙන්වා දෙයි.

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

`Multiplex::new()` homogeneous multi-stream multiplexer create කරයි, `bounded_tx`, `bounded_tx_with_weight` senders attach & `MTx` return. Blocking drain `try_recv`, `recv`, `recv_timeout`, async drain `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` දී timer wheel reuse. Each channel per-round max weight messages drain, `DEFAULT_WEIGHT` 128.

### එකවර චානල්

`oneshot::channel()` `(OneshotTx, OneshotRx)` ආපසු ලබා දේ. ප්‍රේෂකය `send(self, val)` වරයක් පමණක් හඳවමින් ලියයි; ලැබුම්කරු `try_recv`, `recv`, `recv_timeout` භාවිතයෙන් අවහිර කියවීම් කරයි, සෘජුවම `Future` ලෙස හෝ `recv_with_timer` හඳවමින් අහිරකාලීනව රැස් විය හැක; `rt` සබැඳුණු පසු `recv_timeout_async` සහ `bind_ui_wake` සපයයි.

`OneshotPool::new(cap)` max `cap` kernels cache, `channel()` take & complete විට return, subsequent requests cached kernels prioritize.

### Close broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` සහ receiver return කරයි.

`CloseHandle` ක්ලෝන් කළ හැකි අතර, `tx_cnt` විසින් ඉතිරිව ඇති හැන්ඩ්ල් සංඛ්‍යාව ආපසු ලබා දේ; `close` විසින් වත්මන් හැන්ඩ්ලය පැහැදිලිව පරිහරණය කරයි; ප්‍රේෂණ පැත්තේ හැන්ඩ්ලයේ `is_closed` විසින් සියලුම පිළිගැනීම් පැත්ත් අවසන් වී ඇත්ද යන්න දන්වයි. අවසන් හැන්ඩ්ලය මුළු අත කරමින් අත්තේ යාමේදී, පිළිගැනීම් පැත්තේ `recv` විසින් වැසීමේ දෝෂයක් සහිතව ආපසු ලබා දේ.

### Wait groups

`WaitGroup::new`, `with_data`, `with_threshold` රැස් වීමේ කණ්ඩායම් සාදයි; `guard` න් `WaitGuard` ව්‍යුත්පන්න වේ, ආරක්ෂකය විනාශ වන විට ගණන් සංඛ්‍යාව එකකින් අඩු වේ; `set_threshold` හෙවීක්ස් සීමා අගය සජීවීයව සකසයි; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` සිකුරු කිරීම් සහ රැස් වීම්, `rt` සබැඳුණු පසු අතිරේකව `bind_ui_wake` ද ඇත.

`InlineWaitGroup` නියත ජනරණිකයකින් සීමාවක් ලබා දී, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` යන ක්‍රියාකාරීන් සපයයි; එය කවුළුවක ඇතුළත සවි කළ හැක.

### Memory measurement

`examples/mem_audit.rs` counting allocator install, each channel type exact heap allocation events 3 print: construct-පසු, single message send-පසු, drain-පසු remaining spare blocks.

```sh
cargo run -p hio_chan --example mem_audit
```

Inline portions separately `size_of` print කරයි. Bounded rings & message blocks heap portions main, handles & lane arrays inline portions main.

### එකච්ඡු ක්‍රියාකාරකම් සහ දෝෂ

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` generic code same-type endpoints unified handle කරයි.

Errors operation-based: `TrySendErr` has `Full`, `Closed`, `SendErr` receivers all closed indicate, `SendTimeoutErr` has `Timeout`, `Closed`, `TryRecvErr` has `Empty`, `Closed`, `RecvErr` senders all closed indicate, `RecvTimeoutErr` has `Timeout`, `Closed`. Send failure errors `into_inner` message retrieve කරයි.

## කාර්යක්ෂමතාව පරීක්ෂණ විස්තර

${ ./bench/detail.md }
