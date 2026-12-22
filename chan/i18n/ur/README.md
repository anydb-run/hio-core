# hio_chan

hio کا چینل لائبریری: اسی لاک فری کویو کور سے بلاکنگ اینڈ پوائنٹس اور ایسنکرونیس اینڈ پوائنٹس دونوں فراہم کیے جاتے ہیں۔

چینل بنانے پر اسٹیٹک فلیور طے ہو جاتا ہے، اینڈ پوائنٹس زیرو کاپی ریورس ہو سکتے ہیں۔ سسپینڈ اور ویکنگ کے ویٹ نَڈز فیوچر یا کالر اسٹیک فریم پر فکسڈ ہوتے ہیں، عام سینڈ/ریسیو میں ہیپ میموری کا الوٹمنٹ نہیں ہوتا۔

## کارکردگی کا جائزہ

${ ./bench.md }

## بنیادی خصوصیات

- اسٹیک فکسڈ ویٹ نَڈز: `SingleWait` چینل کور میں ان لائن ہوتا ہے، `WaitNode` براہِ راست `RecvFut` اور `SendFut` کا فیلڈ ہوتا ہے، ایسنکرونیس سسپینڈ اور بلاکنگ سسپینڈ ایک ہی اسٹیٹ مشین شیئر کرتے ہیں، ویٹنگ پاتھ پر بکسنگ نہیں ہوتی۔
- اسٹیٹک فلیورز: `spsc`、`mpsc`、`mpmc` کمپائل ٹائم پر کویو امپلیمنٹیشن، پروڈیوس اور کنزیومر کارڈینلٹی اور ویٹنگ رجسٹریشن کا انتخاب کرتے ہیں؛ `Single` اور `Multi` مارکرز سے ہینڈل کلاون اور کراس تھریڈ شیئرنگ کی اجازت طے ہوتی ہے۔
- بلاکنگ اور ایسنکرونیس اینڈ پوائنٹس کی آپسی رابطگی: چار تعمیراتی مجموعے بلاکنگ سینڈ/ریسیو، ایسنکرونیس سینڈ/ریسیو اور مخلوط سینڈ/ریسیو کو ڈھالتے ہیں؛ `into_async`、`into_blocking` براہِ راست کور اونر شپ منتقل کرتے ہیں، ڈیٹا کاپی نہیں ہوتی۔
- واحد ایٹامک ریڈ رائی کا ون شوٹ چینل: `oneshot` سینڈر اور ریسیور کے اپنی اپنی ایگزٹ فلگز سے کور کی تعلق طے کرتا ہے، مکمل ہونے والے راؤنڈ میں ریسیور پر کوئی ایٹامک آپریشن نہیں ہوتی؛ `OneshotPool` کور کو دباور استعمال کرتا ہے تاکہ بار بار الوٹمنٹ سے بچا جا سکے۔
- کلوزنگ برڈکاسٹ: `NullQueue` پیغام نہیں کھینچتا، صرف برڈکاسٹ کرتا ہے کہ تمام سینڈرز بند ہو چکے ہیں؛ `CloseHandle` کلون ہو سکتا ہے، آخری ہینڈل کی ریلیز یا واضح `close` پر ریسیور کو ویکیڈ کیا جاتا ہے۔
- کمپیکٹ ویٹ گروپ: `WaitGroup` ویٹنگ بیٹس، گارڈس کی تعداد اور اوینر کائونٹنگ کو ایک واحد 64 بیٹ ایٹامک لفظ میں پیکنگ کرتا ہے، `guard` اور گارڈ ڈیسٹرکشن میں سے ہر ایک ایک ایٹامک اپڈیٹ چلاتا ہے؛ `InlineWaitGroup` براہِ راست امبیڈ کیا جا سکتا ہے۔
- روٹنگ پرائمیو: `Select` بٹ میپ کے ذریعے زیادہ سے زیادہ 64 چینلز کے آررائول ایونٹس کی رجسٹریشن کرتا ہے، اس حد سے تجاوز پر درخواست کے مطابق اوورفلو ورڈز لگائے جاتے ہیں، بلاکنگ اور اسنکرونیس انتظار دونوں کی حمایت کرتا ہے؛ جب ایڈیکٹیو سلاٹس یکساں قسم کے ہوں تو پوری راؤنڈ اسکیننگ ایک مونو موشنک فنکشن کے اندر مکمل ہو جاتی ہے۔ `TypedSelect` سگنیچر میں ریسیور کی قسم کو مقرر رکھتا ہے، رٹ ٹائم پر `Select` کی اسی راؤنڈ رابن روٹنگ پر چلتا ہے، صرف ٹائپ پیرامیٹرز کے ذریعے کمپائل ٹائم پر غیر مماثل ریسیورز کو مسترد کرتا ہے؛ `Multiplex` ہر چینل کے وزن کے مطابق آئسو مورفک چینلز کو خالی کرتا ہے۔
- سیمل تھریڈ چینلز: `*_local_async` `!Send` اینڈ پوائنٹس واپس کرتا ہے، کمپائلر دونوں سروں کو اسی تھریڈ میں رکھنے کی ضمانت دیتا ہے، اس لیے کور تمام کراس کور ویکنگ فینسس بند کر دیتا ہے۔
- پلیٹ فارم اور گنجائش کے مطابق جاگ پروٹوکول منتخب کریں: کراس-تھریڈ ایپوائنٹ تیار کرتے وقت پروٹوکول کا تعین `barrier::light_barrier_free()` اور گنجائش کے مطابق ہوتا ہے، Linux پر تیز رفتار `membarrier` رجسٹر کیا گیا ہے، Windows پر بڑی گنجائش اور بے حد ایپوائنٹس کے لیے «ہاٹ پاتھ زیرو ہارڈویئر فینس + ریزیڈنٹ سائیڈ پر ایک بار پراسیس لیول ریفریش» والا غیر متناسب پروٹوکول استعمال ہوتا ہے، چھوٹی گنجائش (`cap <= ASYNC_SC_MAX_BOUND`، 256) اور باقی پلیٹ فارمز پر متناسب SC برقرار رہتا ہے، دیکھیے `shared::async_sc_bounded`۔
- اختیاری رن ٹائم انٹیگریشن: `rt` آن کرنے پر، سیمل کور ویکنگ 0 ایٹامک LIFO کوا میں ان کوا ہوتی ہے، ٹائم آؤٹ 4KB ٹائمڈ وہیل کو دباور استعمال کرتا ہے، اور 1Hz ہُک سے سگمینٹڈ کویو کے خالی بلاکس ریکلیمڈ کیے جاتے ہیں۔

## فیچر گیٹنگ

- ڈیفالٹ تعمیر (خالی فیچرز): چینلز، بلاکنگ اور ایسنگ ایپوائنٹس، روٹنگ، وٹنگ گروپس، ون شاپ چینلز اور کلوز بریڈکاسٹ
- `rt` (غیر ڈیفالٹ): [hio_exec](https://docs.rs/hio_exec) متعارف کرایا گیا؛ ایسنگ ایپوائنٹس کے لیے `send_timeout` اور `recv_timeout`، نیز `select_timeout_async`، `recv_timeout_async`، `bind_ui_wake`، `register_reclaim`، `TrimSpare` اور UI جاگ گیٹ شامل کیے گئے
- `spin-stats` (غیر ڈیفالٹ): تھریڈ لوکل سلیکٹر کاؤنٹر (`spin_stat::Stats`، `take` اور `record_*`)، اور `hio_queue/spin-stats` کو فارورڈ کیا جاتا ہے؛ روٹر تھریڈ کے لحاظ سے سلاٹ ڈٹیکشن کی تعداد ریکارڈ کرتا ہے؛ ڈیفالٹ بند ہونے پر شمارے کا اضافی خرچ صفر رہتا ہے

`rt` ماڈیول خود `pub(crate)` ہے، بیرونی طور پر ظاہر نہیں ہوتا؛ فعال کرنے کے بعد صرف crate جڑ سے `TrimSpare` ایکسپورٹ ہوتا ہے، UI ویکنگ گیٹ `ui_wake` ماڈیول اور `ChanUiGate` کے ذریعے ایکسپورٹ ہوتا ہے۔

ایسنکرونیس اینڈ پوائنٹس `rt` پر انحصار نہیں کرتے: `send`、`recv` زیرو بکسنگ فیوچر جنریٹ کرتے ہیں،`send_with_timer`、`recv_with_timer` کسی بھی ٹائمر فیوچر کو قبول کرتے ہیں۔

## فائل لے آؤٹ

- `src/lib.rs`: ماڈیول ڈیکلریشن،اینڈ پوائنٹس اور ایرر ٹائپس کی ری ایکسپورٹ،اور `BlockTx`、`BlockRx`、`AsyncTxOp`、`AsyncRxOp` یونیفائڈ ٹریٹ۔
- `src/error.rs`: چینل آپریشنز اور ٹائم آؤٹ ایرر ٹائپس۔
- `src/block_tx.rs`: بلاکنگ سینڈر اینڈ پوائنٹس `Tx`、`MTx` اور `WeakTx`۔
- `src/block_rx.rs`: بلاکنگ ریسیور اینڈ پوائنٹس `Rx`、`MRx`、`WeakRx` اور اٹریٹر ووز۔
- `src/async_tx.rs`: ایسنکرونیس سینڈر اینڈ پوائنٹس `AsyncTx`、`MAsyncTx` اور زیرو بکسنگ سینڈ فیوچر `SendFut`۔
- `src/async_rx.rs`: ایسنکرونیس ریسیور اینڈ پوائنٹس `AsyncRx`、`MAsyncRx` اور زیرو بکسنگ ریسیو فیوچر `RecvFut`۔
- `src/local.rs`: سیمل تھریڈ اینڈ پوائنٹس `LocalTx`、`LocalRx` اور `!Send` فیوچرز `LocalSendFut`、`LocalRecvFut`۔
- `src/spsc.rs`: سنگل پروڈیوسر سنگل کنزیومر کنسٹرکٹر،اور `Ring`、`One`、`Seg` فلیور ایلیاس۔
- `src/mpsc.rs`: کثیر پروڈیوسر، واحد کنزیومر کنسٹرکٹر، نیز `Ring`، `One`، `Seg`، `SegFifo` اور `Null` اقسام کے ایلیاَسز۔
- `src/mpmc.rs`: کثیر پروڈیوسر، کثیر کنزیومر کنسٹرکٹر، نیز `Ring`، `One`، `Seg`، `SegFifo` اور `Null` اقسام کے ایلیاَسز۔
- `src/flavor.rs`: `Flavor`、`FlavorMp`、`FlavorMc`、`FlavorSelect`、`Single`、`Multi` اسٹیٹک فلیور ڈیفنیشنز۔
- `src/shared.rs`: `ChanShared` کور، 128 بائٹ کیش لائن سے کویو اور کلڈ رفرنس کائونٹ کی علیحدگی۔
- `src/wait/`: واٹنگ رجسٹری `WaitReg`، بلاکنگ نوڈ `BlockNode`، مستقبل میں قفل کیے جا سکنے والا ایسینک نوڈ `WaitNode` اور ان لائن `SingleWait`۔
- `src/wait_multi.rs`: ملٹی ویٹر رجسٹریشن `MultiWait`۔
- `src/select/`: `Select`، `SelectMode`، `SelectToken` اور `SelectRx`، جن میں ایسینک انٹری اور سلوٹ امپلیمنٹیشن شامل ہیں۔
- `src/typed.rs` میں: `Select` کا یکساں قسم کا ٹائپ شیل `TypedSelect` اور `TypedToken`، ٹائپ پیرامیٹرز کے ذریعے کمپائل ٹائم پر ریسیور کو مقرر کیا جاتا ہے۔
- `src/sel_state.rs`: `Select` اور `Multiplex` میں شیئرڈ لاک فری ایراول بیت میپ اور ویٹنگ اسٹیٹ۔
- `src/mux.rs`: ویٹڈ بیلک ڈریئنیگ کا `Multiplex`、`Mux` اور `DEFAULT_WEIGHT`۔
- `src/oneshot.rs`: ون شوٹ چینل `OneshotTx`、`OneshotRx` اور کور پول `OneshotPool`۔
- `src/null.rs`: زیرو بفر کلوزنگ برڈکاسٹ کویو `NullQueue` اور `CloseHandle`۔
- `src/wg.rs`: `WaitGroup`、`InlineWaitGroup` اور `WaitGuard`۔
- `src/stream.rs`: ٹائمر ریسی کی مدد اور دوبارہ استعمال ہونے والے `AsyncStream`、`AsyncSink` پولنگ اسٹیٹ۔
- `src/rt.rs`: `rt` فیچر کے تحت پرائیویٹ ماڈیول، جو `TrimSpare` اور آئڈل بلاک ری کولم ہک فراہم کرتا ہے، صرف crate جڑ سے `TrimSpare` ایکسپورٹ ہوتا ہے۔
- `src/ui_wake.rs` میں `rt` فیچر کے تحت یوزر انٹرفیس کو بیدار کرنے والا یک طرفہ گیٹ `ChanUiGate`، جو [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) کے `SleepGate` کو دوبارہ استعمال کرتا ہے۔
- `src/spin_stat.rs`: `spin-stats` فیچر کے تحت تھریڈ لوکل سلیکٹر کاؤنٹنگ ماڈیول (`Stats`، `take` اور `record_*`)۔
- `examples/basic.rs`: بلاکنگ روٹنگ اور بلاکنگ سے ایسنکرونیس کنورژن کا مکمل ڈیمو۔
- `examples/typed_select.rs`: ایک ہی ٹائپ چینلز `TypedSelect` کا بلاکنگ روٹنگ ڈیمو۔
- `examples/mem_audit.rs`: خالی چینلز کی ریسڈنٹ میموری کی تخنیو، تعمیر، ایک بار سینڈنگ اور ڈریئنیگ کے بعد تین آئٹمز میں الوٹمنٹ ایونٹس کا رپورٹ۔

## استعمال اور انٹرفیس

درج ذیل مکمل مثال `examples/basic.rs` سے مطابقت رکھتی ہے:

```rust
//! بلاکنگ اور ایسنکرونیس مخلوط hio_chan、Select روٹنگ اور rt ٹائم آؤٹ کا مظاہرہ۔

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
  // 1. بلاکنگ MPSC اور کراس OS تھریڈز پر ملٹی چینل Select۔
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

  // 2. بلاکنگ پروڈیوسر -> ایسنکرونیس hio_exec ریسیور اینڈ پوائنٹ، 4KB ٹائمڈ وہیل ٹائم آؤٹ کے ساتھ۔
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

ڈیمو کی آؤٹ پٹ دو لائنیں ہوتی ہیں: `blocking select received: ["alpha", "beta"]` (ترتیب دونوں پروڈیوسر تھریڈز کی ترتیب پر منحصر ہے) اور `hybrid async value: 42`۔ دوسرا حصہ `rt` فیچر آن کرنا ضروری ہے۔

### کنسٹرکٹرز

`hio_chan::spsc`、`mpsc`、`mpmc` میں سے ہر ایک درج ذیل فنکشنس ایکسپورٹ کرتا ہے:

- `bounded_block(cap)`: باؤنڈڈ رِنگ، بلاکنگ سینڈر اور بلاکنگ ریسیور۔
- `bounded_async(cap)`: باؤنڈڈ رِنگ، ایسنکرونیس سینڈر اور ایسنکرونیس ریسیور۔
- `bounded_block_async(cap)`: باؤنڈڈ رِنگ، بلاکنگ سینڈر اور ایسنکرونیس ریسیور۔
- `bounded_async_block(cap)`: باؤنڈڈ رِنگ، ایسنکرونیس سینڈر اور بلاکنگ ریسیور۔
- `one_block()`、`one_async()`: کیپاسٹیٹی 1 کا ہینڈ اوور کویو۔
- `unbounded_block()`、`unbounded_async()`: یون باؤنڈڈ سگمینٹڈ کویو۔
- `unbounded_block_fifo()`、`unbounded_async_fifo()`: یون باؤنڈڈ سگمینٹڈ کویو کا گلوبل افرسٹ ان فارسٹ اؤٹ ویریئنٹ (`SegFifo`)،ٹکٹ نمبر کے ذریعے تمام پروڈیوسرز کے درمیان اور ہینڈل کراس تھریڈ منتقلی کے بعد بھی ریسیو ترتیب کی ضمانت،لاگت یہ کہ ملٹی پروڈیوسر ایک ہی ٹکٹ نمبر لائن شیئر کرتے ہیں۔`mpmc` اور `mpsc` دونوں میں دستیاب۔
- `bounded_local_async(cap)`、`one_local_async()`、`unbounded_local_async()`: `spsc` اور `mpsc` کے سیمل تھریڈ چینلز،`LocalTx` اور `LocalRx` واپس کرتے ہیں۔
- `mpsc` اور `mpmc` میں اضافی طور پر `null_block()`、`null_async()`: کلوزنگ برڈکاسٹ چینل،`CloseHandle` اور ریسیور واپس کرتا ہے۔
- `build(flavor)`، `build_sc(flavor, rx_sc, tx_sc)` اور `new::<F, S, R>()`: کسٹم `Flavor` سے اینڈ پوائنٹ بنانا؛ `build_sc` دونوں سروں کا ویکنگ پروٹوکول لازمی بناتا ہے۔

کنسٹرکٹر اینڈ پوائنٹ جوڑے کے علی اسمس لوٹاتا ہے: `BlockPair<F>`، `AsyncPair<F>`، `BlockAsyncPair<F>` اور `AsyncBlockPair<F>`؛ `spsc` اور `mpsc` میں اسی تھریڈ کا `LocalPair<F>` بھی موجود ہے۔

`mpsc::unbounded_block()`、`mpsc::unbounded_async()` اور `mpsc::unbounded_local_async()` کا `Seg` پروڈیوسر تھریڈ کے لحاظ سے ڈویڈ شدہ یون باؤنڈڈ کویو ہے: ایک ہی پروڈیوسر تھریڈ کے اندر سینڈنگ سختی سے افرسٹ ان فارسٹ اؤٹ ہوتی ہے،مختلف پروڈیوسرز کے درمیان کوئی ترتیب کی ضمانت نہیں۔ڈوئڈنگ تھریڈ کے بجائے سینڈنگ ہینڈل پر مبنی نہیں ہوتی،اس لیے ایک `MTx`、`MAsyncTx` ہینڈل کو دوسرے تھریڈ میں منتقل کرنے کے بعد،اس ہینڈل کے پہلے کے پیغامات نئے تھریڈ کے پیغامات سے بعد میں موصول ہو سکتے ہیں۔کراس تھریڈ منتقلی کے بعد بھی سنگل ہینڈل ترتیب برقرار رکھنی ہو تو اس ہینڈل کو ایک تھریڈ پر فکس کریں یا خود سنکرنائزڈ سینڈنگ کریں۔

گلوبل ترتیب کی ضرورت ہو تو `mpsc::unbounded_block_fifo()` یا `mpsc::unbounded_async_fifo()` (`SegFifo`) استعمال کریں: یہ سنگل ٹکٹ چین برقرار رکھتا ہے، ریسیور تمام پروڈیوسرز کے پیغامات سینڈنگ ترتیب کے مطابق دیکھتا ہے، ہینڈل کراس تھریڈ منتقلی سے ترتیب نہیں بگڑتی؛ لاگت یہ کہ ہر پروڈیوسر ہر پیغام پر ایک ہی ٹکٹ نمبر کیش لائن کے لیے مسابقت کرتا ہے، تھروپٹ پروڈیوسرز کی تعداد کے ساتھ گرتی ہے۔ تھروپٹ اہم ہو اور صرف سیمل تھریڈ ترتیب پر انحصار ہو تو ڈیفالٹ `Seg` استعمال کریں۔

`mpmc::unbounded_block()`、`mpmc::unbounded_async()` کا `Seg` بھی پروڈیوسر تھریڈ کے لحاظ سے ڈویڈ شدہ ہے: 16 آزاد `MpmcSeg` لینز ہر ایک متعدد پروڈیوسرز اور کنزیومرز کو پروسیس کرتی ہیں،کنزیومرز لینز کے درمیان راؤنڈ روبن اسکن کرتے ہیں۔ایک ہی پروڈیوسر تھریڈ میں افرسٹ ان فارسٹ اؤٹ،مختلف پروڈیوسرز کے درمیان کوئی ترتیب نہیں؛ہینڈل کراس تھریڈ منتقلی کا اثر `mpsc` جیسا ہی ہے۔سنگل ہینڈل کراس تھریڈ ترتیب یا گلوبل ٹکٹ ترتیب کی ضرورت ہو تو `mpmc::unbounded_block_fifo()`、`mpmc::unbounded_async_fifo()` (`SegFifo`) استعمال کریں،یہ سنگل `tail`/`head` چین پر واپس آ جاتی ہے،لاگت یہ کہ تمام تھریڈز ایک ہی ٹکٹ نمبر لائن کے لیے مسابقت کرتے ہیں۔

دو ڈیفالٹ `Seg` کی 16 لینز حسبِ ضرورت انسٹال ہوتی ہیں، ہر لین صرف 1/2 سپئر بلاک کیش کرتی ہے، خالی چینل کی ریسڈنٹ میموری تقریباً 1.2 KB (MPSC) اور 0.9 KB (MPMC) ہے، سنگل لین `SegFifo` تقریباً 2.0 KB اور 1.4 KB (`u64` لوڈ)۔ غیر مستعمل لینز پیغام بلاکس نہیں الوٹ کرتیں، ہر پروڈیوسر لین کی پہلی سینڈنگ پر شیلت انسٹال ہو جاتی ہے اور پہلا بلاک الوٹ ہوتا ہے (`u64` پر شیلت 512 بائٹ، بلاک 2072/1024 بائٹ)؛ کنزیومرز `used` بیت میپ سے اسکن کرتے ہیں، اکیلے پروڈیوسر کی اعلیٰ نمبر والی لین میں بھی صرف ایک ہی تلاش ہوتی ہے۔ چینلز زیادہ اور سینڈنگ تھریڈز کم ہوں تو `Ring` یا `SegFifo` ترجیح دیں۔

### بلاکنگ اینڈ پوائنٹس

`Tx`، `MTx` میں `try_send`، `send`، `send_timeout`، `send_batch` اور `send_batch_vec` فراہم ہیں؛ `Rx`، `MRx` میں `try_recv`، `recv`، `recv_timeout`، `recv_batch`، `try_iter`، `iter` فراہم ہیں۔

دونوں سروں پر `len`、`cap`、`is_empty`、`is_full`、`is_closed`、`tx_cnt`、`rx_cnt` کیویری اسٹیٹس دستیاب ہیں،`into_async` ایسنکرونیس اینڈ پوائنٹ میں تبدیلی کرتا ہے۔`MTx`、`MRx` کا `downgrade` `WeakTx`、`WeakRx` دیتا ہے،ورک ہینڈل چینل کی زندگی نہیں بڑھاتے۔

### ایسنکرونیس اینڈ پوائنٹس

`AsyncTx`، `MAsyncTx`، `AsyncRx`، `MAsyncRx` میں `try_send`، `send`، `try_recv`، `recv`، `try_send_batch`، `try_recv_batch` اور `send_with_timer`، `recv_with_timer` فراہم ہیں۔ `rt` فعال کرنے کے بعد `send_timeout`، `recv_timeout`، `bind_ui_wake` اور `register_reclaim` بھی دستیاب ہیں۔ `MAsyncTx`، `MAsyncRx` کا `downgrade` `WeakAsyncTx`، `WeakAsyncRx` دیتا ہے، ضعیف ہینڈل چینل کی زندگی نہیں بڑھاتا۔

`AsyncTx` اور `AsyncRx` ایک واحد انتظار سلاٹ رجسٹری استعمال کرتے ہیں؛ `send`، `recv` اور ان کے ٹائمنگ متبادل نسخے `&mut self` کو منفرد طور پر استعمال کرتے ہیں، اس لیے ایک ہی نقطۂ رابطے پر صرف ایک معطل future موجود رہ سکتا ہے؛ `MAsyncTx` اور `MAsyncRx` متعدد منتظرین کی رجسٹری استعمال کرتے ہیں اور پھر بھی `&self` رکھتے ہیں، لہٰذا وہ بیک وقت انتظار کر سکتے ہیں۔

`AsyncStream` اور `AsyncSink` بناتے وقت بالترتیب `AsyncRx` اور `AsyncTx` کو منفرد طور پر استعمال کرتے ہیں (`new(&mut rx)`، `new(&mut tx)`)، اور پولنگ کے ادوار میں برقرار رہنے والی future حالت محفوظ کرتے ہیں تاکہ select لوپ بار بار ارسال اور وصولی کی پولنگ کر سکے۔

### سیمل تھریڈ چینلز

جب دونوں سروں کا استعمال ایک ہی تھریڈ میں ہو،تو ویکنگ پروٹوکول کی فینس صرف لاگت ہیں۔`spsc::bounded_local_async`、`mpsc::bounded_local_async` وغیرہ کنسٹرکٹرز `LocalTx`、`LocalRx` واپس کرتے ہیں،جن کا `PhantomData<Rc<()>>` اینڈ پوائنٹس اور `send`、`recv` سے بننے والے فیوچرز کو `!Send` بنا دیتا ہے،کمپائلر کراس تھریڈ منتقلی کو مسترد کرتا ہے،کور اس کے مطابق `sc_fence`、`light_barrier` اور پارکنگ ایج فینسز کو سکیپ کر دیتا ہے۔

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// اسی تھریڈ میں غیر بلاکنگ سینڈ/ریسیو براہِ راست ممکن ہے، متبادل چلنے پر کبھی نہیں رکتا۔
tx.try_send(1).expect("جگہ موجود ہے");
assert_eq!(rx.try_recv().expect("کوا میں شامل"), 1);

// رِنگ بھر جائے تو send فیوچر ویکنگ رجسٹر کرتا ہے، اسی تھریڈ کے دوسرے سرے کی ڈی کوا کے انتظار میں۔
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` میں `try_send`、`send`、`try_send_batch` اور اسٹیٹس کیویری دستیاب ہیں،`LocalRx` میں `try_recv`、`recv`、`try_recv_batch` اور اسٹیٹس کیویری دستیاب ہیں۔`mpsc` کا `LocalTx` اسی تھریڈ میں `clone` ہو سکتا ہے،`spsc` کا کلون نہیں ہو سکتا۔

سیمل تھریڈ اینڈ پوائنٹس بلاکنگ سینڈ/ریسیو،`into_blocking`、ورک ہینڈل،`Select` رجسٹریشن اور `register_reclaim` فراہم نہیں کرتے: یہ انٹرفیسز کور کو دوسرے تھریڈ کو دے دیتے ہیں یا کراس تھریڈ باؤنڈری متعارف کراتے ہیں،جو فینس فری شرط سے ٹکراتا ہے۔

### ویکنگ پروٹوکول

تھریڈز کے درمیان نقطۂ رابطے کے بند ہونے کے لیے ڈیکر کے دو راستے ہیں؛ بناتے وقت پلیٹ فارم اور گنجائش کے مطابق ان میں سے ایک منتخب کیا جاتا ہے (`shared::async_sc` / `shared::async_sc_bounded`؛ بلاکنگ نقطۂ رابطے اور ایسنک نقطۂ رابطے ایک ہی اصول کی پیروی کرتے ہیں، صرف مخلوط ساخت میں بلاکنگ نقطۂ رابطے کو غیر متناسب والے راستے پر مقرر کیا جاتا ہے):

- غیر متوازن: ہٹ پاتھ پر پروڈیوسر صرف `light_barrier` چلاتا ہے،Linux پر `MEMBARRIER_CMD_PRIVATE_EXPEDITED` رجسٹرڈ،(یا Windows) تو یہ `compiler_fence` ہے،یعنی ہر پیغام پر زیرو ہارڈویئر فینس؛پارکنگ سائیڈ پر ایک پروسیس لیول `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`)۔
- متوازن SC: دونوں سروں پر پیبلش اور پروب کے درمیان ایک بار `fence(SeqCst)` چلا جاتا ہے،ہر پیغام پر تقریباً 7.5 ns،لیکن پارکنگ پر پروسیس لیول ریفریش کی ضرورت نہیں۔

غیرِ متوازن اسکیم ہر پیغام میں دو فینسز بچاتی ہے، لاگت صرف حقیقی پیرکنگ پر آتی ہے۔ جب پیرکنگ کی شرح کم ہو تو یہ زیادہ تیز ہوتی ہے (تھروٹ پٹ اسسائنریوں میں −25% سے −44%)، لیکن پیرکنگ گھنی ہو تو یہ 1.5 سے 1.6 گنا پیچھے رہ جاتی ہے (کیپاسٹی 1 والے پنگ پونگ فارم میں)۔ اسی لیے باؤنڈڈ انڈ پوائنٹس کا ڈیفالٹ ویلیو یوں ہوتا ہے: `cap <= ASYNC_SC_MAX_BOUND` (256) پر SC استعمال ہوتا ہے، `cap > 256` اور ان باؤنڈڈ انڈ پوائنٹس پر پلیٹ فارم کا ڈیفالٹ غیرِ متوازن پروٹوکول استعمال ہوتا ہے؛ `Multiplex` ہر اسٹریم کو اپنی کیپاسٹی کے مطابق طرف منتخب کرتا ہے۔ `chan/rt_*_park` اسسائنریوں میں `_asym` موازنہ خطوط شامل ہیں، `chan/rt_*_b100` اسسائنریوں میں `_sc` موازنہ خطوط شامل ہیں، اور `./tool/benchGuard.js` ان کے میڈین ریشو کے ذریعے اس اصول کے دونوں سروں کو محفوظ رکھتا ہے۔

### روٹنگ

`Select::new(mode)` ایک سلیکٹر بناتا ہے، جبکہ `add` ایک `Result<usize, SelectError>` واپس کرتا ہے؛ کامیابی کی صورت میں اس میں سلاٹ نمبر شامل ہوتا ہے؛ `remove` رجسٹریشن منسوخ کرتا ہے، اور `active_cnt` رجسٹرڈ چینلوں کی تعداد شمار کرتا ہے۔ ایک ہی وصول کنندہ سلیکٹر میں زیادہ سے زیادہ ایک سلاٹ رکھ سکتا ہے، اور منفرد منتظر (SPSC/MPSC) وصول کنندہ ایک وقت میں صرف ایک سلیکٹر سے منسلک ہو سکتا ہے؛ کسی بھی قید کی خلاف ورزی پر `SelectError::AlreadySelected` واپس کیا جاتا ہے اور موجودہ ربط برقرار رہتا ہے۔ متعدد منتظرین (MPMC) والے وصول کنندے کو کئی سلیکٹرز کے درمیان بانٹا جا سکتا ہے۔ سلیکٹر زیادہ سے زیادہ `sel_state::SLOT_CAP` سلاٹس رجسٹر کر سکتا ہے؛ اس حد سے تجاوز پر `add`، `SelectError::Full` واپس کرتا ہے؛ مسترد ہونے والا `add` ریڈی بیٹ میپ کو تبدیل نہیں کرتا، اور رجسٹریشن کا خرچ پہلے سے رجسٹرڈ چینلوں کی تعداد سے آزاد رہتا ہے۔

بلاکنگ ویٹنگ میں `try_select`、`select`、`select_timeout` استعمال ہوتے ہیں؛ایسنکرونیس ویٹنگ میں `select_async`、`select_with_timer`،اور `select_timeout_async` `rt` میں ٹائمڈ وہیل دباور استعمال کرتا ہے۔`SelectMode` کی `Rr`、`Rand`،`Bias` متعدد چینلز ایک ساتھ ریڈی ہونے پر اسکن ترتیب طے کرتیں۔

`SelectToken::slot_idx` سلاٹ نمبر پڑھتا ہے، `recv` متعلقہ ریسیور سے پیغام نکالتا ہے؛ ٹوکن کا بغیر استعمال ڈیسٹرکشن ہونے پر پیشگی ذاپہ سلاٹ ری لیز ہو جاتا ہے۔

`state` وہ `sel_state::SelState` واپس کرتا ہے جو سلیکٹر اور مختلف چینلوں کے درمیان مشترک ہوتا ہے؛ دوسرے تھریڈز اس کے ذریعے انتظار کی حالت دیکھ سکتے ہیں (`is_waiting_sc`)، کیونکہ سلیکٹر خود تھریڈز کے درمیان مشترک نہیں ہوتا۔

جب متعدد ریسیور اقسام یکساں ہوں تو `TypedSelect` استعمال کیا جا سکتا ہے: یہ سائنچر میں ریسیور قسم کو فکس کرتا ہے اور رن ٹائم پر `SelectMode::Rr` والا `Select` ہی چلاتا ہے؛ سلاٹس، بٹ میپس، یکساں قسم کی اسکیننگ اور جاگ پروٹوکول بالکل یکساں رہتے ہیں۔ ٹائپ پیرامیٹر صرف کمپائل ٹائم پر مختلف اقسام کے ریسیورز کو مسترد کرتا ہے۔ انٹرفیس `Select` جیسا ہی ہے: `add`، `remove`، `active_cnt`، `try_select`، `select`، `select_timeout`، `select_async`، `select_with_timer`؛ `rt` کے تحت مزید `select_timeout_async` بھی دستیاب ہے۔ `TypedToken::slot_idx` سلاٹ انڈیکس دیتا ہے، اور `recv(&R)` پیغام نکالتا ہے۔

درج ذیل مظاہرہ `examples/typed_select.rs` سے مطابقت رکھتا ہے:

```rust
//! اسی نوع کے چینلوں پر طے شدہ قسم کے `TypedSelect` کے استعمال کی نمائندگی۔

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

`Multiplex::new()` آئیسمورفک ملٹی اسٹریم میلکسیر بناتا ہے،`bounded_tx`、`bounded_tx_with_weight` سینڈر اینڈ پوائنٹس کو ہانگ کرتے ہیں اور `MTx` واپس کرتے ہیں۔بلاکنگ ڈریئنیگ میں `try_recv`、`recv`、`recv_timeout` استعمال ہوتے ہیں،ایسنکرونیس ڈریئنیگ میں `recv_async`、`recv_with_timer`،اور `recv_timeout_async` `rt` میں ٹائمڈ وہیل دباور استعمال کرتا ہے۔ہر چینل ہر راؤنڈ میں وزن کے برابر پیغامات ڈریئن کرتا ہے زیادہ سے زیادہ،`DEFAULT_WEIGHT` 128 ہے۔

### ون شوٹ چینلز

`oneshot::channel()`، `(OneshotTx, OneshotRx)` واپس کرتا ہے۔ سینڈر `send(self, val)` صرف ایک بار بلا کیا جا سکتا ہے؛ ریسیور `try_recv`، `recv` اور `recv_timeout` کے ذریعے بلاک ہو کر پڑھتا ہے، یا براہِ راست `Future` کے طور پر استعمال کرکے یا `recv_with_timer` بلا کر ایسنگ طور پر انتظار کر سکتا ہے؛ `rt` فعال ہونے پر `recv_timeout_async` اور `bind_ui_wake` بھی دستیاب ہوتے ہیں۔

`OneshotPool::new(cap)` زیادہ سے زیادہ `cap` کورز کو کیش کرتا ہے،`channel()` انہیں لیتا ہے اور مکمل ہونے پر واپس کرتا ہے،بعد کی درخواستیں پہلے کیشڈ کورز کو دباور استعمال کرتی ہیں۔

### کلوزنگ برڈکاسٹ

`mpsc::null_block()`،`mpsc::null_async()`،`mpmc::null_block()`،`mpmc::null_async()` `CloseHandle` اور ریسیور واپس کرتے ہیں۔

`CloseHandle` کو کلون کیا جا سکتا ہے؛ `tx_cnt` باقی ہینڈلز کی تعداد واپس کرتا ہے، جبکہ `close` موجودہ ہینڈل کو صاف طور پر استعمال کر کے ختم کر دیتا ہے؛ ارسال کنندہ ہینڈل کا `is_closed` بتاتا ہے کہ تمام وصول کنندہ نکل چکے ہیں یا نہیں۔ آخری ہینڈل آزاد ہونے پر وصول کنندہ کے `recv` کو بند ہونے کی غلطی کے ساتھ واپسی ملتی ہے۔

### ویٹ گروپس

`WaitGroup::new`، `with_data` اور `with_threshold` وٹنگ گروپس بناتے ہیں؛ `guard` سے `WaitGuard` اخذ ہوتا ہے، جس کے ڈسٹراکٹر پر شمارہ ایک کم ہو جاتا ہے؛ `set_threshold` جاگ تھری شہل کو متحرک طور پر تبدیل کرتا ہے؛ `cnt`، `is_ready`، `data`، `wait`، `wait_timeout` اور `wait_async` سے معلومات معلوم کی جا سکتی ہیں اور انتظار کیا جا سکتا ہے۔ `rt` فعال ہونے پر `bind_ui_wake` بھی دستیاب ہے۔

`InlineWaitGroup` کونسٹنٹ جنیرک سے تھری شولڈ طے کرتا ہے،`add`،`done`،`done_many`،`cnt`،`is_ready`،`wait`،`wait_timeout` فراہم کرتا ہے،خود کو اسٹرکچر میں امبیڈ کیا جا سکتا ہے۔

### میموری ناپ

`examples/mem_audit.rs` کائونٹنگ الوکیٹر انسٹال کرتا ہے،ہر چینل کے لیے تین درست ہیپ الوٹمنٹ ایونٹس پرنٹ کرتا ہے: تعمیر کے بعد،ایک پیغام کی سینڈنگ کے بعد،اور ڈریئنیگ کے بعد بھی پکڑے ہوئے سپئر بلاکس۔

```sh
cargo run -p hio_chan --example mem_audit
```

ان لائن حصہ الگ سے `size_of` سے پرنٹ ہوتا ہے۔باؤنڈڈ رِنگ اور پیغام بلاکس ہیپ حصے پر مبنی ہیں،ہینڈلز اور ڈوئڈ لینز اری ان لائن حصے پر مبنی ہیں۔

### یونیفائڈ آپریشنز اور ایررز

`BlockTx`，`BlockRx`،`AsyncTxOp`،`AsyncRxOp` جنیرک کوڈ کو اسی قسم کے اینڈ پوائنٹس کو یکجہت طریقے سے ہینڈل کرنے دیتے ہیں۔

ایRRس آپریشن کے لحاظ سے الگ ہیں: `TrySendErr` میں `Full`،`Closed` ہیں،`SendErr` کا مطلب ہے تمام ریسیورز بند،`SendTimeoutErr` میں `Timeout`،`Closed` ہیں،`TryRecvErr` میں `Empty`،`Closed` ہیں،`RecvErr` کا مطلب ہے تمام سینڈرز بند،`RecvTimeoutErr` میں `Timeout`،`Closed` ہیں۔سینڈنگ ناکامی کے ایررز سب `into_inner` سے پیغام واپس لے سکتے ہیں۔

## کارکردگی کی جانچ کی تفصیلات

${ ./bench/detail.md }
