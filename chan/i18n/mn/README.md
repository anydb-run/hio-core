# hio_chan

hio-ийн каналын сан: Нэг л гүүргүй дарааллын цөм зэрэгцэн blocking endpoint болон async endpoint-ийг хангадаг.

Канал үүсгэх үед статик төрөл тодорхойлогдох ба endpoint-үүд zero-copy-аар чиглэлээ солих боломжтой. Сулжих болон ойлуулахын wait node-ууд ирээдүй эсвэл үзүүлэгчийн stack frame-д бэхлэгддэг, парх илгээлт-авалт үйлдэлд heap дээр memory allocation хийхгүй.

## Ажиллагааны үнэлгээ

${ ./bench.md }

## Үндсэн онцлогууд

- Stack-д бэхлэгдсэн wait node: `SingleWait` нь каналын цөмд inline-аар байрлах ба `WaitNode` нь `RecvFut`, `SendFut`-ийн field хэсэг болж ажилладаг. Async сулжилт болон blocking сулжилт нэг л state machine-ийг хуваалдаг, wait path дээр boxing хийхгүй.
- Статик төрөл: `spsc`, `mpsc`, `mpmc` нь compile-time-д дарааллын implementation, producer болон consumer cardinality болон wait registry-г сонгох; `Single` ба `Multi` марк handle-үүдийг clone болон thread-ийн хооронд хуваасан боломжийг илтгэнэ.
- Blocking болон async endpoint-үүд хамтардаг: Дөрвөн үйлдвэрлэх хослол blocking илгээлт-авалт, async илгээлт-авалт болон хос өөр өөр илгээлт-авалтыг хамарна; `into_async`, `into_blocking` нь цөмийн эзэмшлийг шууд шилжүүлнэ, data-г хуулахгүй.
- Нэг удаагийн atomic read-modify-write бүхий oneshot канал: `oneshot` нь илгээгч болон авагчийн тус тусын exit flag-аар цөмийн эзэмшлийг тодорхойлох ба дууссан нэг өргүүрэлд авагч талд atomic үйлдэлгүй; `OneshotPool` цөмийг дахин ашиглахын тулд repeated allocation-ыг бууруулдаг.
- Close broadcast: `NullQueue` message дамжуулахгүй, зөвхөн бүх илгээгчүүд хаагдсныг broadcast хийдэг; `CloseHandle` clone болох ба сүүлийн handle чөлөөлөгдөх эсвэл `close` хийх үед авагч талыг ойлуулах.
- Хамааралтай wait group: `WaitGroup` нь wait bit, guard count болон owner count-ыг нэг 64-бит atomic word-д хамта хуваасан, `guard` болон guard-ийн destructor нь тус бүр нэг удаа atomic update хийнэ; `InlineWaitGroup` шууд embed-лэх боломжтой.
- Маршрут сонгох примитив: `Select` нь битмаапаар хамгийн ихдээ 64 каналын ирэлт үйл явдлыг бүртгэдэг, хэтэрсэн үед шаардлагаар overflow үгийг нэмж холбоно, блок болон асинхрон хүлээлтийг дэмждэг; идэвхтэй слодууд ижил төрөл байхад бүтэн эргийн сканыг мономорф функцинд гүйцэтгэнэ. `TypedSelect` нь signature-д хүлээн авагчийн төрлийг тогтоосон байдаг, runtime-д `Select`-ийн ижил round-robin маршрут сонголтыг хэрэглэнэ, зөвхөн төрлийн параметрээр компилацийн үед өөр төрлийн хүлээн авагчийг үл зөвшөөрнө; `Multiplex` нь канал бүрийн жин ёсоор ижил бүтэцтэй каналыг drain хийнэ.
- Нэг thread-ийн канал: `*_local_async` нь `!Send` endpoint буцаах ба compiler нь хоёр тал нь нэг thread дээр хэвээр байхыг баталгаажуулна, цөм нь үүний дагуу бүх cross-core wake fence-ийг хаана.
- Платформ болон багтаамжаар сэрээлэлтийн протоколыг сонгоно: сүлжээ хоорондын эцсийн цэгийг байгуулахдаа `barrier::light_barrier_free()` болон багтаамжаас шалтгаалан протоколыг тодорхойлно; Linux дээр хурдасгасан `membarrier`-ыг бүртгэсэн, Windows дээр их багтаамжтай болон хязгааргүй эцсийн цэгүүд «халуун замаар тэг хатуу эд ангийн хашаа + зогсоолын талд нэг удаагийн процессын түвшний шинэчлэлт» хэмээх тэгш бус протоколыг хэрэглэнэ; бага багтаамжтай (`cap <= ASYNC_SC_MAX_BOUND`, 256) болон бусад платформууд дээр тэгш хэлбэрлэгдсэн SC-г хэвээр хадгална, `shared::async_sc_bounded`-ыг харна уу.
- Өгөгдмөл runtime integration: `rt` идэвхжүүлэхэд, same-core wake нь 0 atomic LIFO queue-д орох, timeout нь 4KB timer wheel-ыг дахин ашиглах, 1Hz hook-оор segmented queue-ийн idle block-ыг хураах.

## Feature gate

- Харьцангуй байгуулалт (шинж чанаргүй): сувг, хаалттай болон асинхрон эцсийн цэг, замын сонголт, хүлээлтийн бүлэг, нэг удаагийн сувг болон хаалтын дэлгэрэнгүй мэдээлэл
- `rt` (харьцангуй биш): [hio_exec](https://docs.rs/hio_exec)-ийг оруулна; асинхрон эцсийн цэгүүдэд `send_timeout`, `recv_timeout`, мөн `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` болон UI сэрээлэлтийн хаалгыг нэмнэ
- `spin-stats` (харьцангуй биш): сүлжээний локал сонгогчийн тоологч (`spin_stat::Stats`, `take` болон `record_*`) болон `hio_queue/spin-stats`-ыг дамжуулна; замын сонгогч сүлжээний дагуу слотын илрүүлэлтийн тоог бүртгэнэ; харьцангуй байдлаар унтраасан үед тооллогын зардал тэг байна

`rt` модуль нь өөрөө `pub(crate)` бөгөөд гадагш ил гаргахгүй; идэвхжүүлэхэд crate-ийн суургаас зөвхөн `TrimSpare`-г экспортлоно, UI босголтын хаалга нь `ui_wake` модуль ба `ChanUiGate`-ээр экспортлогдоно.

Async endpoint нь `rt`-д хамааралгүй: `send`, `recv` нь zero-boxing future үүсгэх, `send_with_timer`, `recv_with_timer` нь arbitrary timer future хүлээж авна.

## Файлын бүтцэ

- `src/lib.rs`: Module declaration, endpoint болон error type re-export, мөн `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` unified trait.
- `src/error.rs`: Канал үйлдэл болон timeout error type.
- `src/block_tx.rs`: Blocking илгээгч `Tx`, `MTx` болон `WeakTx`.
- `src/block_rx.rs`: Blocking авагч `Rx`, `MRx`, `WeakRx` болон iterator view.
- `src/async_tx.rs`: Async илгээгч `AsyncTx`, `MAsyncTx` болон zero-boxing send future `SendFut`.
- `src/async_rx.rs`: Async авагч `AsyncRx`, `MAsyncRx` болон zero-boxing recv future `RecvFut`.
- `src/local.rs`: Same-thread endpoint `LocalTx`, `LocalRx` болон `!Send` future `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: SPSC constructor, мөн `Ring`, `One`, `Seg` төрлийн alias.
- `src/mpsc.rs`: олон үйлдвэрлэгч, нэг хэрэглэгчийн байгуулагч, мөн `Ring`, `One`, `Seg`, `SegFifo`, `Null` төрлүүдийн нэрний хувилбарууд.
- `src/mpmc.rs`: олон үйлдвэрлэгч, олон хэрэглэгчийн байгуулагч, мөн `Ring`, `One`, `Seg`, `SegFifo`, `Null` төрлүүдийн нэрний хувилбарууд.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` статик төрлийн definition.
- `src/shared.rs`: `ChanShared` цөм, 128 byte cache line-ээр queue болон cold ref count-ийг тусдаа тусгаарлах.
- `src/wait/`: хүлээлтийн бүртгэл `WaitReg`, блок болгогч нөөт `BlockNode`, ирээдүйд тогтмол болгох боломжтой async нөөт `WaitNode` болон инлайн `SingleWait`.
- `src/wait_multi.rs`：Олон хүлээгчийн бүртгэл `MultiWait`。
- `src/select/`: `Select`, `SelectMode`, `SelectToken`, `SelectRx` — async нүүр ба слотын хийлтийг агуулсан.
- `src/typed.rs`: `Select`-ийн ижил төрлийн төрлийн хавцал (shell) `TypedSelect` ба `TypedToken`, төрлийн параметрээр компилацийн үед хүлээн авагчийг тогтооно.
- `src/sel_state.rs`: `Select` болон `Multiplex`-д хуваалагдсан lock-free arrival bitmap болон wait state.
- `src/mux.rs`: Weighted batch drain `Multiplex`, `Mux` болон `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Oneshot канал `OneshotTx`, `OneshotRx` болон kernel pool `OneshotPool`.
- `src/null.rs`: Zero-buffer close broadcast queue `NullQueue` болон `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` болон `WaitGuard`.
- `src/stream.rs`: Timer race helper болон дахин ашиглах `AsyncStream`, `AsyncSink` poll state.
- `src/rt.rs`: `rt` онцлог дорх хувийн модуль, `TrimSpare` ба хоосон блок буцаалтын хөрхөөлийг өгнө, crate-ийн суургаас зөвхөн `TrimSpare`-г экспортлно.
- `src/ui_wake.rs`: `rt` онцлогийн хүрээнд нэг талт UI сэрээлтийн хаалга болох `ChanUiGate`, [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs)-ийн `SleepGate`-ыг дахин ашиглана.
- `src/spin_stat.rs`: `spin-stats` шинж чанарын үеийн сүлжээний локал сонгогчийн тооллын модуль (`Stats`, `take` болон `record_*`).
- `examples/basic.rs`: Blocking routing болон blocking-ээс async шилжих бүтэн demo.
- `examples/typed_select.rs`: Нэг төрлийн каналын `TypedSelect` blocking routing demo.
- `examples/mem_audit.rs`: Idle каналын resident memory-г тоолох, constructor, нэг илгээлт ба drain хийсний дараа гурван тал дээр allocation event илэрхийлэх.

## Ашиглалт болон interface

Дараах бүтэн жишээ `examples/basic.rs`-тэй тохирно:

```rust
//! Blocking болон async хос хувилбартай hio_chan, Select routing болон rt timeout-ийн demo.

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
  // 1. Blocking MPSC болон OS thread-ийн хоорондох олон каналын Select.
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

  // 2. Blocking producer -> async hio_exec receiver, 4KB timer wheel timeout-той.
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

Demo нь хоёр мөр хандалгана: `blocking select received: ["alpha", "beta"]` (дорвонд нь хоёр producer thread-ийн дарааллаас хамаарна) болон `hybrid async value: 42`. Нөгөө хэсэг `rt` feature идэвхжүүлсэн байх ёстой.

### Constructor

`hio_chan::spsc`, `mpsc`, `mpmc` нь тус тус дараах function-үүдийг export хийх:

- `bounded_block(cap)`: Bounded ring, blocking илгээгч болон blocking авагч.
- `bounded_async(cap)`: Bounded ring, async илгээгч болон async авагч.
- `bounded_block_async(cap)`: Bounded ring, blocking илгээгч болон async авагч.
- `bounded_async_block(cap)`: Bounded ring, async илгээгч болон blocking авагч.
- `one_block()`, `one_async()`: Capacity 1-ийн handoff queue.
- `unbounded_block()`, `unbounded_async()`：Хязгааргүй хэсэглэгдсэн цуваа。
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Unbounded segmented queue-ийн global FIFO variant (`SegFifo`), ticket number-аар бүх producer-үүдийн хооронд болон handle thread шилжүүлсний дараа ч receiver order-ыг хангах, төлбөр нь multi-producer нэг ticket line-ийг хуваалдаг. `mpmc` болон `mpsc` нь хоёул дэмждэг.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` болон `mpsc`-ийн same-thread channel, `LocalTx` болон `LocalRx` буцаах.
- `mpsc` болон `mpmc` нь өөр `null_block()`, `null_async()`: Close broadcast channel, `CloseHandle` болон receiver буцаах.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` болон `new::<F, S, R>()`: хувийн `Flavor`-аас төгсгөлийг бүрдүүлнэ; `build_sc` нь хоёр талын босголтын протоколыг хүчтэй шаардана.

Үүсгэгчид нь төгсгөлийн хосын элбүүд: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>`, `AsyncBlockPair<F>`; `spsc` ба `mpsc`-д нэг хулгисын `LocalPair<F>`-ийн нэмэлтээр.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` болон `mpsc::unbounded_local_async()`-ийн `Seg` нь producer thread-ээр хуваагдсан unbounded queue: Нэг producer thread доторх илгээлт нь нарийвчилсан FIFO, өөр өөр producer-үүдийн хооронд order guarantee хийхгүй. Хуваах үндэслэл нь thread буюу send handle биш, иймд нэг `MTx`, `MAsyncTx` handle-ийг өөр thread-д шилжүүлэхэд тухайн handle-ийн өмнөх messages нь шинэ thread-ийн message-үүдээс хоцрох боломжтой. Thread шилжүүлсний дараа ч single-handle order хэвээр байлгах хэрэгтэй бол тухайн handle-ийг нэг thread дээр бэхлэн илгээх эсвэл өөрөө synchronization хийх.

Global order шаардлага байвал `mpsc::unbounded_block_fifo()` эсвэл `mpsc::unbounded_async_fifo()` (`SegFifo`) хэрэглэх: Энэ нь single ticket chain-ийг хадгалах ба receiver нь илгээлтийн дарааллаар бүх producer-ийн message-ийг харах, handle thread шилжүүлсэн ч дараалал алдахгүй; төлбөр нь multi-producer бүр илгээлтийн бүрэлдэхүүнд нэг ticket cache line-ийг эзлэх, throughput нь producer тоогоор буурах. Throughput урьдчилсан ба зөвхөн single-thread order-д итгэж байвал default `Seg` хэрэглэх.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`-ийн `Seg` мөн producer thread-ээр хуваагдсан: 16 тусдаа `MpmcSeg` lane тус бүр multi-producer болон multi-consumer-ийг тусдаа хянах, consumer нь lane-үүдийн хооронд round-robin scan хийх. Нэг producer thread дотор FIFO, өөр өөр producer-үүдийн хооронд orderгүй; handle thread шилжүүлсний нөлөө нь `mpsc`-тэй ижил. Single-handle cross-thread order эсвэл global ticket order шаардлага байвал `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) хэрэглэх, энэ нь single `tail`/`head` chain-д буцдаг, төлбөр нь бүх thread нэг ticket line-ийг эзлэх.

Хоёр default `Seg`-ийн 16 lane нь шаардлагаар суурилах, тус бүр 1/2 reserve block зөвхөн cache-лэх, idle каналын resident ойролцоогоор 1.2 KB (MPSC) болон 0.9 KB (MPMC), single lane `SegFifo` нь ойролцоогоор 2.0 KB болон 1.4 KB (`u64` payload). Ашиглаагүй lane-д message block allocation хийхгүй, producer lane-ийн эхний илгээлтэд л wrapper суурилах болон эхний block-ыг тохируулах (`u64`-д wrapper 512 byte, block 2072 / 1024 byte); consumer нь `used` bitmap-ээр scan хийх, нэг producer нь өндөр numbered lane-д байсан ч зөвхөн нэг lane-ийг probe хийх. Канал олон, send thread цөөн үед `Ring` эсвэл `SegFifo`-ийг урьдчилсан.

### Blocking endpoint

`Tx`, `MTx` нь `try_send`, `send`, `send_timeout`, `send_batch`, `send_batch_vec` өгнө; `Rx`, `MRx` нь `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` өгнө.

Хоёр талд л `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` status query, `into_async`-аар async endpoint-д шилжих. `MTx`, `MRx`-ийн `downgrade`-аар `WeakTx`, `WeakRx` авах, weak handle нь channel-ийн lifetime-ийг уртасгахгүй.

### Async endpoint

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` нь `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, мөн `send_with_timer`, `recv_with_timer` өгнө. `rt` идэвхжүүлэхэд `send_timeout`, `recv_timeout`, `bind_ui_wake`, `register_reclaim` нэмэгдэнэ. `MAsyncTx`, `MAsyncRx`-ийн `downgrade`-ээр `WeakAsyncTx`, `WeakAsyncRx` гардаг, сул тулгаа нь сувгийн амьдралыг уртасгахгүй.

`AsyncTx`, `AsyncRx` нь нэг хүлээлтийн слотын бүртгэлийг ашиглана; `send`, `recv` болон тэдгээрийн хугацаатай хувилбарууд `&mut self`-ыг тусгайлан авдаг тул нэг төгсгөлд зөвхөн нэг түр хэвтэж буй future байж болно; `MAsyncTx`, `MAsyncRx` нь олон хүлээгчдийн бүртгэлийг ашигласан ч `&self` хэвээр тул зэрэг хүлээж болно.

`AsyncStream`, `AsyncSink` нь бүтээгдэхдээ харгалзан `AsyncRx`, `AsyncTx`-ыг тусгайлан авна (`new(&mut rx)`, `new(&mut tx)`); цикл хооронд хадгалагдах future-ийн төлөвийг хадгалж, select мөчлөгөөр дахин дахин илгээх, хүлээн авахад ашиглагдана.

### Нэг хэлхээний канал

Хоёр тал нь нэг thread-д ашиглах үед wake protocol-ын fence нь зөвхөн хараалаа болно. `spsc::bounded_local_async`, `mpsc::bounded_local_async` гэх мэт constructor-үүд `LocalTx`, `LocalRx` буцаах, тэдгээрийн `PhantomData<Rc<()>>` нь endpoint болон `send`, `recv` үүсгэх future-үүдийг `!Send` болгох ба compiler нь thread шилжүүлэлтийг хорих, цөм нь үүний дагуу `sc_fence`, `light_barrier` болон park-side fence-ийг давхаргаар хаах.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Нэг thread-ийн дотор шууд non-blocking илгээлт-авалт хийх боломжтой, ээлжлэн ажиллахад хэзээ сулжихгүй.
tx.try_send(1).expect("хөлтэй байна");
assert_eq!(rx.try_recv().expect("queue-д орсон"), 1);

// Ring дүүргэсэн үед send future wake registration хийх, нэг thread-ийн эсрэг талын queue-аас гарахыг хүлээх.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` нь `try_send`, `send`, `try_send_batch` болон status query хангадаг, `LocalRx` нь `try_recv`, `recv`, `try_recv_batch` болон status query хангадаг. `mpsc`-ийн `LocalTx` нь нэг thread-ийн дотор `clone` болох, `spsc`-ийн нь clone болохгүй.

Same-thread endpoint нь blocking илгээлт-авалт, `into_blocking`, weak handle, `Select` registration болон `register_reclaim`-ийг хангахгүй: Эдгээр interface нь цөмийг өөр thread-д оролцоо болон cross-thread boundary-г оруулж ирнэ, fence-гүй нөхцлөөр зөрөх.

### Wake protocol

Урсгал хоорондын төгсгөлүүдэд Dekker-ийн хоёр хаалтын зам байна; бүтээхдээ платформ болон багтаамжаас хамааран хоёрын нэгийг сонгоно (`shared::async_sc` / `shared::async_sc_bounded`; блоклогч болон асинхрон төгсгөлүүд ижил дүрмийг дагадаг, зөвхөн холимог бүтээлтийн үед блоклогч талыг асимметрийн талд тогтооно):

- Asymmetric: Hot path дээр producer нь зөвхөн `light_barrier` хийх, Linux дээр `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (эсвэл Windows) бүртгэгдсэн үед энэ нь `compiler_fence` болно, өөрөөр хэлбэл message бүрт hardware fence-гүй; park тал нь process-level `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) нэг удаа төлөх.
- Symmetric SC: Хоёр тал нь publish болон probe-ийн хооронд тус бүр нэг `fence(SeqCst)` хийх, message бүрт ойролцоогоор 7.5 ns, гэхдээ park-д process-level refresh хэрэггүй.

Асимметрик арга нь мессеж бүрд хоёр барьц хэмнэдэг; зардал нь зөвхөн үнэн зогсолтод л тооцогддог. Зогсолтын эзэлт бага үед илүү хурдан (нүүрэл шугамын −25% −44%), гэтэл зогсолт нягт үед урваа 1.5–1.6 дахин удаашруулдаг (хэмжээ 1-ийн пинг-понг хэлбэр). Тиймээс хязгаарлагдмат төгсгөлөөр дундаж хугацаа хэмнэх: `cap <= ASYNC_SC_MAX_BOUND` (256) нь SC-ийг сонгоно, `cap > 256` ба хязгааргүй төгсгөлүүд платформын дундаж хугацаа асимметрик тохиргоог хэрэглэнэ; `Multiplex` нь зургааныг дундаж хугацаа хэмнэх эзлэх хүчин чадал дундаж хугацааг тооцох. `chan/rt_*_park` тохиолдолд `_asym` харьцуулж хэрэглэх эзлэх хүчин чадалтай, `chan/rt_*_b100` тохиолдолд `_sc` харьцуулж хэрэглэх эзлэх хүчин чадалтай, `./tool/benchGuard.js` нь медиан харьцаагаар энэ дүрмийн хоёр хэсгийг хамгаална.

### Routing

`Select::new(mode)` сонгогч бүтээж, `add` нь `Result<usize, SelectError>` буцаах бөгөөд амжилттай бол слотын дугаарыг агуулна; `remove` бүртгэлийг цуцлах бөгөөд `active_cnt` нь бүртгэгдсэн сувгуудын тоог тоолно. Нэг хүлээн авагч төгсгөл сонгогчид хамгийн ихдээ нэг слот эзэлнэ; нэг хүлээгчтэй (SPSC/MPSC) хүлээн авагч төгсгөл нэгэн цагт зөвхөн нэг сонгогчтой холбогдож болно; эдгээр нөхцөлийн аль нэгийг зөрчвөл `SelectError::AlreadySelected` буцаж, өмнөх холбоо хэвээр үлдэнэ. Олон хүлээгчтэй (MPMC) хүлээн авагч төгсгөлийг олон сонгогч хуваалцан ашиглаж болно. Сонгогч хамгийн ихдээ `sel_state::SLOT_CAP` слот бүртгэж чадна; хязгаар давбал `add` нь `SelectError::Full` буцаана; татгалзсан `add` нь бэлэн байдал битийн зураглалыг өөрчлөхгүй, бүртгэх зардал нь аль хэдийн бүртгэгдсэн сувгуудын тооноос үл хамаарна.

Blocking wait нь `try_select`, `select`, `select_timeout` хэрэглэх; async wait нь `select_async`, `select_with_timer` хэрэглэх, `select_timeout_async` нь `rt`-д timer wheel-ыг дахин ашиглах. `SelectMode`-ийн `Rr`, `Rand`, `Bias` нь олон канал икэйгээд үүссэн үед scan order-ыг тодорхойлох.

`SelectToken::slot_idx`-ээр зайны дугарыг унших, `recv` нь харгалзах хүлээгч угуас мессеж авах; token-ыг хэрэглээгүйгээр учрах үед заархалгүй зайг чөлөөлнө。

`state` нь сонгогч болон сувгууд хамтран ашигладаг `sel_state::SelState`-ыг буцаана; бусад урсгал энэ байдлаар хүлээлтийн төлөвийг (`is_waiting_sc`) ажиглаж болно, учир нь сонгогч өөрөө урсгал хооронд ашиглагддаггүй.

Хэд хэдэн хүлээн авагчийн төрөл ижил байвал `TypedSelect`-ийг ашиглаж болно: түүний гаралтын тэмдэглэгээнд хүлээн авагчийн төрлийг тогтоон барина; ажиллагааны үед `SelectMode::Rr`-ийг ашигладаг `Select` болно, слот, битийн зураг, ижил төрлийн скан болон сэрээлэлтийн протокол бүрэн адил байна; төрлийн параметр нь зөвхөн компиляцийн үед өөр төрлийн хүлээн авагчийг хориглоно. Интерфейс нь `Select`-тэй адил: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt`-ийн үед нэмж `select_timeout_async` бий. `TypedToken::slot_idx` нь слотын индексийг өгнө, `recv(&R)` нь мессежийг гарган авна.

Дараах demo нь `examples/typed_select.rs`-тэй тохирно:

```rust
//! Ижил төрлийн сувгууд дээр төрөл нь тогтсон `TypedSelect`-ийг ашиглах жишээ.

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

`Multiplex::new()` нь homogeneous multi-stream multiplexer үүсгэх, `bounded_tx`, `bounded_tx_with_weight` нь send endpoint-ыг холбож `MTx` буцаах. Blocking drain нь `try_recv`, `recv`, `recv_timeout` хэрэглэх, async drain нь `recv_async`, `recv_with_timer` хэрэглэх, `recv_timeout_async` нь `rt`-д timer wheel-ыг дахин ашиглах. Канал бүр нэг round-д хамгийн ихдээ weight тооны message drain хийх, `DEFAULT_WEIGHT` нь 128.

### Oneshot канал

`oneshot::channel()` нь `(OneshotTx, OneshotRx)` буцаана. Илгээгч `send(self, val)`-ыг зөвхөн нэг удаа дуудаж болно; хүлээн авагч `try_recv`, `recv`, `recv_timeout` ашиглан хаалттай уншина, мөн шууд `Future` болгон ашиглах эсвэл `recv_with_timer` дуудаж асинхрон хүлээж болно; `rt`-ийг идэвхжүүлсний дараа `recv_timeout_async` болон `bind_ui_wake` өгнө.

`OneshotPool::new(cap)` нь хамгийн ихдээ `cap` kernel cache хийх, `channel()` нь авах болон дуусахад буцаах, дараах request нь cache kernel-ыг урьдчилсан ашиглах.

### Close broadcast

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` нь `CloseHandle` болон receiver буцаах.

`CloseHandle`-ыг хуулж болно; `tx_cnt` нь үлдсэн гарын авлагын тоог буцааж, `close` нь одоогийн гарын авлагыг ил тодорхой хэрэглэнэ; илгээгч гарын авлагын `is_closed` нь бүх хүлээн авагч төгсгөл гарсан эсэхийг мэдээлнэ. Сүүлийн гарын авлага чөлөөлөгдөхөд хүлээн авагч төгсгөлийн `recv` хаасан алдаа буцаана.

### Wait group

`WaitGroup::new`, `with_data`, `with_threshold` нь хүлээлтийн бүлэг үүсгэнэ; `guard` нь `WaitGuard`-ыг гарган авч, хамгаалагчийн сүйрлийн үед тоог нэгээр бууруулна; `set_threshold` нь сэрээлэлтийн босгыг динамик тохируулна; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` нь мэдээлэл шалгах болон хүлээх үйлдлүүд юм; `rt`-ийг идэвхжүүлсний дараа нэмж `bind_ui_wake` бий.

`InlineWaitGroup` нь generic constant-аар threshold өгөх, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` хангадаг, өөрийнх нь struct-д embed болох.

### Memory measurement

`examples/mem_audit.rs` нь counting allocator суурилах, бүрэлдэхүүн каналыг хамарсан гурван нарийн heap allocation event хандалгана: constructor-ийн дараа, нэг message илгээлтийн дараа, болон drain хийсний дараа хадгалагдаж байгаа reserve block.

```sh
cargo run -p hio_chan --example mem_audit
```

Inline хэсэг нь `size_of`-аар тусдаа хандалгана. Bounded ring болон message block нь heap хэсгээр өндөртэй, handle болон lane array нь inline хэсгээр өндөртэй.

### Unified operation болон error

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` нь generic code-д нэг төрлийн endpoint-ыг нэгтгэн хяналтыг хангадаг.

Error нь operation-аар ялгах: `TrySendErr` нь `Full`, `Closed` бүхий; `SendErr` нь бүх receiver хаагдсаныг илтгэх, `SendTimeoutErr` нь `Timeout`, `Closed` бүхий; `TryRecvErr` нь `Empty`, `Closed` бүхий; `RecvErr` нь бүх илгээгч хаагдсаныг илтгэх, `RecvTimeoutErr` нь `Timeout`, `Closed` бүхий. Илгээлтийн алдаа бүхэлд нь `into_inner`-ээр message-ийг буцааж авна.

## Гүйцэтгэлийн үнэлгээний дэлгэрэнгүй мэдээлэл

${ ./bench/detail.md }
