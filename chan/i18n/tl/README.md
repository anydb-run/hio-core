# hio_chan

Libreriya ng channel ng hio: ang iisang lock-free queue kernel na parehong naglala ng blocking endpoint at async endpoint.

Kinukumpirma ang static flavor noong paglikha ng channel; maaaring i-reorient ang mga endpoint nang walang copy. Nakapin sa future o sa caller's stack frame ang mga wait node para sa suspension at wakeup; walang heap allocation sa karaniwang send/recv.

## Pagsusuri sa Pagganap

${ ./bench.md }

## Mga Pangunahing Katangian

- Stack-pinned wait node: ang `SingleWait` ay inline sa loob ng channel kernel, ang `WaitNode` ay direktang field ng `RecvFut` at `SendFut`, ang async suspension at blocking suspension ay nagbabahagi ng iisang state machine, walang boxing sa wait path.
- Static flavor: ang `spsc`, `mpsc`, `mpmc` ay pinipili sa compile-time ang queue implementation, production at consumption cardinality, at wait registry; ang `Single` at `Multi` ay nagpapaliwanag kung pwedeng i-clone ang handle at i-share sa iba't ibang thread.
- Mutual interoperability ng blocking at async endpoints: apat na construction combination ang sumasaklaw sa blocking send/recv, async send/recv, at mixed send/recv; ang `into_async`, `into_blocking` ay direkta na ilipat ang kernel ownership, walang pag-copy ng data.
- Isang-atomic read-modify-write one-shot channel: ginagamit ng `oneshot` ang exit flag ng sender at receiver upang tukuyin ang pag-aman ng kernel, walang atomic operation sa receiver para sa tapos na round; ang `OneshotPool` ay iniaaks ang kernel upang maiwasan ang paulit-ulit na allocation.
- Close broadcast: ang `NullQueue` ay hindi magdala ng message, pinagpapalaganap lamang ito na natapos na ang lahat ng sender; ang `CloseHandle` ay maaaring i-clone, ang huling handle na mailalabas o ang eksplisitong `close` ang magpapa-wake ng receiver.
- Compact wait group: ang `WaitGroup` ay pinakamaliit na 64-bit atomic word ang wait bit, guard count, at owner count, ang `guard` at ang destructor ng guard ay bawat isa ay isang atomic update; ang `InlineWaitGroup` ay direktang mai-embed.
- Mga routing primitive: Ginagamit ng `Select` ang bitmap upang i-register ang mga arrival event ng hanggang 64 channel; kapag nalampanan, ididikit ang mga overflow word ayon sa kinakailangan; suportado ang blocking at async na paghihintay. Kapag same-type ang mga active slot, ang buong round scan ay natutapos sa loob ng iisang single-state function. Itinakda ng `TypedSelect` ang type ng receiver sa signature; sa runtime ay sumusunod sa iisang round-robin routing ng `Select`, at ginagamit lamang ang mga type parameter upang i-reject sa compile-time ang mga magkakaibang type ng receiver; ididrain ng `Multiplex` ang mga isomorphic channel ayon sa per-channel weight.
- Same-thread channels: ang `*_local_async` ay nagbabalik ng `!Send` endpoints, ginagamitan ng compiler na manatili ang parehong dulo sa iisang thread, kaya pinapara ng kernel ang lahat ng cross-core wakeup fences.
- Piliin ang wake-up protocol ayon sa platform at kapasidad: kapag binubuo ang cross-thread endpoint, tinutukoy ang protocol batay sa `barrier::light_barrier_free()` at kapasidad. Sa Linux, nakarehistro ang pinabilis na `membarrier`; sa Windows, ang malalaking kapasidad at unbounded na endpoint ay gumagamit ng asymmetric protocol na "zero hardware fence sa hot path + isang process-level refresh sa panahon ng pagtigil", habang ang maliliit na kapasidad (`cap <= ASYNC_SC_MAX_BOUND`, 256) at iba pang platform ay nananatili sa symmetric SC. Tingnan ang `shared::async_sc_bounded`.
- Opiksyonal na runtime integration: pag-nag-enable ng `rt`, ang same-core wakeup ay 0-atomic LIFO enqueue, ang timeouts ay nagsasama ng 4KB timer wheel, at may 1Hz hook upang ma-reclaim ang idle blocks ng segmented queue.

## Mga Feature Gate

- Default na build (walang feature): mga channel, blocking at asynchronous na endpoint, routing, wait group, one-time channel, at close broadcast
- `rt` (hindi default): nagpapasok ng [hio_exec](https://docs.rs/hio_exec); nagdaragdag ng `send_timeout` at `recv_timeout` para sa mga asynchronous na endpoint, pati na rin `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare`, at UI wake-up gate
- `spin-stats` (hindi default): thread-local na selector counter (`spin_stat::Stats`, `take`, at `record_*`) at ipinapasa ang `hio_queue/spin-stats`; itinatala ng router ang bilang ng slot probe bawat thread; kapag naka-off bilang default, zero ang overhead ng pagbibilang

Ang `rt` module mismo ay `pub(crate)` at hindi iina-expose pataas; pagkatapos i-enable, inii-export lamang ang `TrimSpare` sa pamamagitan ng crate root, samantalang ang UI wake gate ay inii-export sa pamamagitan ng `ui_wake` module at `ChanUiGate`.

Hindi nagdepende ang async endpoints sa `rt`: ang `send`, `recv` ay gumagawa ng zero-boxing future, ang `send_with_timer`, `recv_with_timer` ay tumatanggap ng anumang timer future.

## Pagkakaayos ng Mga File

- `src/lib.rs`: mga deklarasyon ng module, re-export ng endpoint at error types, at `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` na unified traits.
- `src/error.rs`: mga error type para sa channel operations at timeouts.
- `src/block_tx.rs`: blocking sender na `Tx`, `MTx` at `WeakTx`.
- `src/block_rx.rs`: blocking receiver na `Rx`, `MRx`, `WeakRx` at iterator view.
- `src/async_tx.rs`: async sender na `AsyncTx`, `MAsyncTx` at zero-boxing send future `SendFut`.
- `src/async_rx.rs`: async receiver na `AsyncRx`, `MAsyncRx` at zero-boxing receive future `RecvFut`.
- `src/local.rs`: same-thread endpoints na `LocalTx`, `LocalRx` at `!Send` futures na `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer constructors, at `Ring`, `One`, `Seg` flavor aliases.
- `src/mpsc.rs`: constructor para sa multi-producer single-consumer, pati na rin ang mga type alias na `Ring`, `One`, `Seg`, `SegFifo`, at `Null`.
- `src/mpmc.rs`: constructor para sa multi-producer multi-consumer, pati na rin ang mga type alias na `Ring`, `One`, `Seg`, `SegFifo`, at `Null`.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` na static flavor definitions.
- `src/shared.rs`: `ChanShared` kernel, 128-byte cache-line separation ng queue at cold reference count.
- `src/wait/`: wait registry `WaitReg`, blocking node `BlockNode`, asynchronous node `WaitNode` na maaaring ipakulong sa isang future, at inline `SingleWait`.
- `src/wait_multi.rs`: multi-waiter registry na `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken`, at `SelectRx`, kasama ang asynchronous entry point at slot implementation.
- `src/typed.rs`: Ang same-type type shell ng `Select` — ang `TypedSelect` at `TypedToken` — na gumagamit ng type parameter upang itakda ang receiver sa compile-time.
- `src/sel_state.rs`: lock-free arrival bitmap at wait state na ginagamit ng `Select` at `Multiplex`.
- `src/mux.rs`: weighted batch drain na `Multiplex`, `Mux` at `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: one-shot channel na `OneshotTx`, `OneshotRx` at kernel pool na `OneshotPool`.
- `src/null.rs`: zero-buffer close broadcast queue na `NullQueue` at `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` at `WaitGuard`.
- `src/stream.rs`: timer race helper at reusable `AsyncStream`, `AsyncSink` poll state.
- `src/rt.rs`: private module sa ilalim ng `rt` feature; nagbibigay ng `TrimSpare` at idle block reclaim hook, inii-export lamang ang `TrimSpare` sa pamamagitan ng crate root.
- `src/ui_wake.rs`: Sa ilalim ng `rt` feature, ang `ChanUiGate` ay isang single-edge na UI wake-up gate, na gumagamit muli ng `SleepGate` mula sa [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: thread-local na selector counting module sa ilalim ng `spin-stats` feature (`Stats`, `take`, at `record_*`).
- `examples/basic.rs`: buong demo ng blocking routing at blocking-to-async conversion.
- `examples/typed_select.rs`: blocking routing demo ng `TypedSelect` sa same-type channels.
- `examples/mem_audit.rs`: nagkukuwenta ng resident memory ng idle channels, nagsasalaysay ng allocation events sa tatlong item: pagkukumpila, isang send, at pag-drain.

## Paggamit at Interface

Ang sumusunod na complete example ay kumakatawan sa `examples/basic.rs`:

```rust
//! Demo ng mixed blocking at async na hio_chan, Select routing, at rt timeouts.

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
  // 1. Blocking MPSC at cross-OS-thread multi-channel Select.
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

  // 2. Blocking producer -> async hio_exec receiver, may 4KB timer wheel timeout.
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

Ang demo output ay dalawang linya: `blocking select received: ["alpha", "beta"]` (ang order ay depende sa pagkakasunod ng dalawang producer threads) at `hybrid async value: 42`. Kailangan ng pangalawang bahagi ang na-enable na `rt` feature.

### Mga Constructor

`hio_chan::spsc`, `mpsc`, `mpmc` ay bawat isa ay nag-e-export ng mga sumusunod na function:

- `bounded_block(cap)`: bounded ring, blocking sender at blocking receiver.
- `bounded_async(cap)`: bounded ring, async sender at async receiver.
- `bounded_block_async(cap)`: bounded ring, blocking sender at async receiver.
- `bounded_async_block(cap)`: bounded ring, async sender at blocking receiver.
- `one_block()`, `one_async()`: capacity-1 handoff queue.
- `unbounded_block()`, `unbounded_async()`: unbounded segmented queue.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: global FIFO variant ng unbounded segmented queue (`SegFifo`), pinapanatili ang receive order sa pamamagitan ng ticket numbers kahit multiple producers at pag-move ng handles sa ibang threads, ang bayad ay isang shared ticket line ng multiple producers. Available sa `mpmc` at `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: same-thread channels ng `spsc` at `mpsc`, nagbabalik ng `LocalTx` at `LocalRx`.
- `mpsc` at `mpmc` ay may karagdagang `null_block()`, `null_async()`: close broadcast channels, nagbabalik ng `CloseHandle` at receiver.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)`, at `new::<F, S, R>()`: nagbuuo ng endpoint mula sa custom `Flavor`; pinipilit ng `build_sc` ang wake protocol sa dalawang dulo.

Ang constructor ay nagbabalik ng endpoint pair aliases: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>`, at `AsyncBlockPair<F>`; para sa `spsc` at `mpsc`, mayroon pang same-thread `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` at `mpsc::unbounded_local_async()` na `Seg` ay per-producer-thread lane unbounded queue: ang send sa iisang producer thread ay strict FIFO, walang order guarantee sa pagitan ng iba't ibang producers. Ang lane division ay base sa thread, hindi sa send handle, kaya pag-i-move ng `MTx`, `MAsyncTx` handle sa ibang thread, ang mga nakaraang message ng handle na iyon ay maaaring mas mahuli kaysa sa mga message na ginawa ng bagong thread. Kung kailangan ng single-handle order na mananatili kahit pag-move sa ibang thread, siguraduhing i-pin ang handle sa iisang thread para sa sending, o i-synchronize ang sending sa sarili mo.

Kung kailangan ng global order, gumamit ng `mpsc::unbounded_block_fifo()` o `mpsc::unbounded_async_fifo()` (`SegFifo`): ito ay nagpapatupad ng single ticket chain, ang receiver ay nakakakita ng mga message ng lahat ng producers sa order ng sending, walang reordering kahit pag-move ng handles sa ibang threads; ang bayad ay ang bawat producer sa pag-iipon ng bawat message ay nakikipag-imbis sa iisang ticket cache line, ang throughput ay bumababa bilang lumalaki ang bilang ng producers. Kung pinagbabawasan ang throughput at kinakailangan lang ang single-thread order, gumamit ng default `Seg`.

Ang `mpmc::unbounded_block()`, `mpmc::unbounded_async()` na `Seg` ay parehong per-producer-thread lane: 16 na independent na `MpmcSeg` lanes, bawat isa ay naghahandle ng multiple producers at multiple consumers, ang consumers ay round-robin scan sa pagitan ng mga lanes. Strict FIFO sa iisang producer thread, walang order sa pagitan ng iba't ibang producers; ang epekto ng handle sa ibang thread ay katulad ng `mpsc`. Kung kailangan ng single-handle cross-thread order o global ticket order, gumamit ng `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), bumabalik sa iisang `tail`/`head` chain, ang bayad ay lahat ng threads ay nakikipag-imbis sa iisang ticket line.

Ang 16 lanes ng default `Seg` ay inilalagay as needed, bawat isa ay may 1/2 spare block, ang idle channel resident ay approximately 1.2 KB (MPSC) at 0.9 KB (MPMC), single-lane `SegFifo` ay approximately 2.0 KB at 1.4 KB (`u64` payload). Ang mga hindi ginagawa na lanes ay walang allocation ng message blocks, ang bawat producer lane ay inilalagay ang shell at pinagkumpila ang unang block sa unang send (`u64` na shell 512 bytes, block 2072/1024 bytes); ang consumer ay nag-scan gamit ang `used` bitmap, iisang producer na nasa high-number lane ay iisang probe lamang. Kung maraming channels pero kaunting send threads, piliin ang `Ring` o `SegFifo`.

### Mga Blocking Endpoint

`Tx` at `MTx` ay nagbibigay ng `try_send`, `send`, `send_timeout`, `send_batch`, at `send_batch_vec`; `Rx` at `MRx` ay nagbibigay ng `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, at `iter`.

Ang parehong dulo ay may `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` na query states, `into_async` ay nagpapalit sa async endpoint. Ang `downgrade` ng `MTx`, `MRx` ay nagbibigay ng `WeakTx`, `WeakRx`, ang weak handles ay hindi pinapalawak ang buhay ng channel.

### Mga Async Endpoint

`AsyncTx`, `MAsyncTx`, `AsyncRx`, at `MAsyncRx` ay nagbibigay ng `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, pati na rin ang `send_with_timer` at `recv_with_timer`. Pagkatapos i-enable ang `rt`, mayroon pa ang `send_timeout`, `recv_timeout`, `bind_ui_wake`, at `register_reclaim`. Ang `downgrade` ng `MAsyncTx` at `MAsyncRx` ay nagbabalik ng `WeakAsyncTx` at `WeakAsyncRx`; ang weak handle ay hindi nagpapahaba ng buhay ng channel.

Ginagamit ng `AsyncTx` at `AsyncRx` ang isang single-waiting-slot na registry; eksklusibong hinuhiram ng `send`, `recv`, at ng mga timed variant nito ang `&mut self`, kaya isang pending future lang ang maaari sa parehong endpoint; ginagamit naman ng `MAsyncTx` at `MAsyncRx` ang multi-waiter na registry, `&self` pa rin, kaya maaaring mag-concurrent na hintay.

Kapag ginagawa, eksklusibong hinuhiram ng `AsyncStream` at `AsyncSink` ang `AsyncRx` at `AsyncTx` ayon sa pagkakasunod-sunod (`new(&mut rx)`, `new(&mut tx)`), at iniimbak ang future state na tumatawid sa mga poll, para paulit-ulit na i-poll ng select loop ang pagpapadala at pagtanggap.

### Mga Same-Thread Channel

Kung ang parehong dulo ay nasa iisang thread, ang fences ng wakeup protocol ay walang kailangan. Ang mga constructors tulad ng `spsc::bounded_local_async`, `mpsc::bounded_local_async` ay nagbabalik ng `LocalTx`, `LocalRx`, ang kanilang `PhantomData<Rc<()>>` ay ginagawang `!Send` ang endpoints at ang `send`, `recv` futures, pinagbabawal ng compiler ang pag-move sa ibang thread, kaya pinapara ng kernel ang `sc_fence`, `light_barrier` at park-edge fences.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Sa iisang thread, maaaring direkta ang non-blocking send/recv, hindi magpapa-hinto kapag pag-aalter.
tx.try_send(1).expect("may libre na slot");
assert_eq!(rx.try_recv().expect("naka-enqueue"), 1);

// Kapag puno ang ring, ang send future ay nagreregister ng wakeup, inaasahang may dequeue sa katabing thread.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ay may `try_send`, `send`, `try_send_batch` at status queries, `LocalRx` ay may `try_recv`, `recv`, `try_recv_batch` at status queries. Ang `LocalTx` ng `mpsc` ay maaaring i-clone sa iisang thread, hindi kaysa sa `spsc`.

Hindi nag-a-offer ng blocking send/recv, `into_blocking`, weak handles, `Select` registration at `register_reclaim` ang same-thread endpoints: ang mga interface na iyan ay nagpapasa ng kernel sa ibang thread o nakaka-introduce ng cross-thread boundary, lumalabag sa zero-fence premise.

### Mga Wakeup Protocol

May dalawang paraan para isara ang Dekker edge sa mga cross-thread endpoint; sa paggawa, pipiliin isa batay sa platform at kapasidad (`shared::async_sc` / `shared::async_sc_bounded`; sinusunod ng blocking at asynchronous endpoint ang iisang tuntunin, at sa mixed construction, ang blocking side lang ang nakapirmi sa asymmetric na route):

- Asymmetric: ang producer sa hot path ay gumagawa lamang ng `light_barrier`, kung registered ang accelerated `MEMBARRIER_CMD_PRIVATE_EXPEDITED` sa Linux (o sa Windows), ito ay `compiler_fence`, ibig sabihin zero hardware fences per message; ang park side ay nagbabayad ng isang process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symmetric SC: ang bawat dulo ay nagpapatupad ng isang `fence(SeqCst)` sa pagitan ng publication at probing, approximately 7.5 ns per message, pero walang kailangan ng process-level flush sa park.

Ang asymmetric na solusyon ay nagtitipon ng dalawang fence bawat mensahe; ang sakri ay nararanasan lamang tuwing talagang nagpapa-park. Kapag mababa ang parking rate, mas mabilis ito (sa throughput scenario, −25% −44%), ngunit kapag matigas ang parking, kalahulan ng 1.5–1.6 beses (sa ping-pong na hugis na capacity 1). Kaya ang default ng bounded endpoint ay: `cap <= ASYNC_SC_MAX_BOUND` (256) ay SC, habang `cap > 256` at ang unbounded endpoint ay platform default na asymmetric protocol; ang `Multiplex` ay pumipili ng gilid ayon sa sariling capacity ng bawat stream. May `_asym` na baseline row ang `chan/rt_*_park` scenario, at may `_sc` na baseline row ang `chan/rt_*_b100` scenario; ang `./tool/benchGuard.js` ay gumagamit ng median ratio nila upang panatuhin ang magkabilang dulo ng patakaran na ito.

### Routing

Nililikha ng `Select::new(mode)` ang selector; ang `add` ay nagbabalik ng `Result<usize, SelectError>`, at kung matagumpay, kasama nito ang slot number; binabawi ng `remove` ang registration, habang binibilang ng `active_cnt` ang mga registered channel. Ang isang receiving endpoint ay maaaring sumakop ng hanggang isang slot sa selector; ang single-waiter (SPSC/MPSC) receiving endpoint ay maaari lang i-bind sa isang selector sa bawat panahon; kung lalabagin ang alinman sa constraint, ibabalik ang `SelectError::AlreadySelected` at mananatili ang dating binding. Ang multi-waiter (MPMC) receiving endpoint ay maaaring ibahagi ng maraming selector. Maaaring mag-register ang selector ng hanggang `sel_state::SLOT_CAP` na slot; kapag lumampas, ibabalik ng `add` ang `SelectError::Full`; hindi binabago ng tinanggihang `add` ang ready bitmap, at ang registration cost ay hindi nakadepende sa bilang ng registered channel.

Ang blocking wait ay gumagamit ng `try_select`, `select`, `select_timeout`; ang async wait ay gumagamit ng `select_async`, `select_with_timer`, ang `select_timeout_async` ay nagsasamantala ng timer wheel sa `rt`. Ang `Rr`, `Rand`, `Bias` ng `SelectMode` ay nagdedesisyon ng scan order kung parehong ready ang multiple channels.

`SelectToken::slot_idx` ay bumabasa ng slot number, `recv` ay humihila ng message sa corresponding receiver; kung ang token ay hindi consum'd bago ma-drop, ang reserved slot ay malalabas.

Ibinabalik ng `state` ang `sel_state::SelState` na shared ng selector at ng bawat channel; maaaring gamitin ng ibang thread ito para i-observe ang waiting state (`is_waiting_sc`), dahil hindi cross-thread ang selector mismo.

Kapag magkakapareho ang uri ng maraming receiver, maaaring gamitin ang `TypedSelect`: itinakda nito ang uri ng receiver sa signature, at sa runtime ay `Select` lang ito na gumagamit ng `SelectMode::Rr`; pareho ang slot, bitmap, type-homogeneous scan, at wake-up protocol. Ang type parameter ay nagsisilbi lamang para tanggihan ang iba't ibang uri ng receiver sa compile time. Pareho ang interface nito sa `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; sa ilalim ng `rt`, mayroon ding `select_timeout_async`. Ibinibigay ng `TypedToken::slot_idx` ang slot, at kinukuha ng `recv(&R)` ang mensahe.

Ang sumusunod na demo ay kumakatawan sa `examples/typed_select.rs`:

```rust
//! Ipinapakita ang paggamit ng type-fixed na `TypedSelect` sa mga same-type channel.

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

`Multiplex::new()` ay lumilikha ng isomorphic multi-stream multiplexer, `bounded_tx`, `bounded_tx_with_weight` ay nakikipag-attach ng senders at nagbabalik ng `MTx`. Ang blocking drain ay gumagamit ng `try_recv`, `recv`, `recv_timeout`, ang async drain ay gumagamit ng `recv_async`, `recv_with_timer`, ang `recv_timeout_async` ay nagsasamantala ng timer wheel sa `rt`. Bawat channel bawat round ay maximum na drain weight messages, ang `DEFAULT_WEIGHT` ay 128.

### Mga One-shot Channel

Ang `oneshot::channel()` ay nagbabalik ng `(OneshotTx, OneshotRx)`. Ang sender na `send(self, val)` ay maaari lamang tawagin nang isang beses; ang receiver ay gumagamit ng `try_recv`, `recv`, at `recv_timeout` para sa blocking read, o maaari ring direktang gamitin bilang `Future` o tumawag ng `recv_with_timer` para sa asynchronous wait; kapag naka-enable ang `rt`, mayroon ding `recv_timeout_async` at `bind_ui_wake`.

`OneshotPool::new(cap)` ay nag-cache ng hanggang `cap` kernels, ang `channel()` ay humihila at binubutihan pagkatapos ma-complete, ang mga susunod na request ay pinaprioridad ang cached kernels.

### Close Broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` ay nagbabalik ng `CloseHandle` at receiver.

Maaaring i-clone ang `CloseHandle`; ibinabalik ng `tx_cnt` ang natitirang bilang ng handle, at hayag na na-consume ng `close` ang kasalukuyang handle; ipinag-uulat ng `is_closed` ng send-side handle kung lahat na ba ng receive-side endpoint ay nagsara. Kapag na-release ang huling handle, magbabalik ang `recv` sa receive side ng close error.

### Mga Wait Group

Ang `WaitGroup::new`, `with_data`, at `with_threshold` ay lumilikha ng wait group; ang `guard` ay nagde-derive ng `WaitGuard`, at binabawasan nito ang count sa pag-destructure; ang `set_threshold` ay dinamikong nag-a-adjust ng wake-up threshold; ang `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, at `wait_async` ay para sa pag-query at paghihintay; kapag naka-enable ang `rt`, mayroon ding `bind_ui_wake`.

`InlineWaitGroup` ay may const generic threshold, may `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, maaaring direktang i-embed sa loob ng struct.

### Pagsukat ng Memory

`examples/mem_audit.rs` ay nag-a-install ng counting allocator, para sa bawat channel type ay nagsasalaysay ng tatlong exact heap allocation events: pagkatapos ng construction, pagkatapos ng isang message send, at ang remaining spare blocks pagkatapos ng drain.

```sh
cargo run -p hio_chan --example mem_audit
```

Ang inline portion ay hiwalay na nagsasalaysay gamit ang `size_of`. Ang bounded rings at message blocks ay dominant sa heap portion, ang handles at lane arrays ay dominant sa inline portion.

### Mga Unified Operations at Errors

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ay nagbibigay ng generic code na uniform na pagproseso ng same-type endpoints.

Ang mga errors ay naihiwalay base sa operation: `TrySendErr` ay may `Full`, `Closed`, `SendErr` ay nagpapahiwatig na lahat ng receivers ay nakasara, `SendTimeoutErr` ay may `Timeout`, `Closed`, `TryRecvErr` ay may `Empty`, `Closed`, `RecvErr` ay nagpapahiwatig na lahat ng senders ay nakasara, `RecvTimeoutErr` ay may `Timeout`, `Closed`. Ang lahat ng send failure errors ay maaaring ma-recover ng message gamit ang `into_inner`.

## Mga Detalye ng Pagtatasa ng Pagganap

${ ./bench/detail.md }
