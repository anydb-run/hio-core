# hio_chan

کتابخانه کانال hio: یک هسته صف بدون قفل، به‌طور هم‌زمان انتهای مسدود و ناهمگام را فراهم می‌کند.

نوع ثابت کانال هنگام ساخت تعیین می‌شود و انتها می‌تواند بدون کپی جهت را عوض کند. گره‌های انتظار برای توقف و بیداری روی future یا فریم پشته فراخوانی‌کننده ثابت هستند و فرستادن/دریافت عادی هیچ حافظه توده‌ای تخصیص نمی‌دهد.

## ارزیابی عملکرد

${ ./bench.md }

## ویژگی‌های اصلی

- گره انتظار ثابت روی پشته: `SingleWait` به‌صورت درون‌خطی در هسته کانال قرار دارد، `WaitNode` مستقیماً به‌عنوان فیلد `RecvFut` و `SendFut` عمل می‌کند، توقف ناهمگام و توقف مسدود یک ماشین حالت مشترک را به‌کار می‌برند و مسیر انتظار جعبه‌بندی نمی‌کند.
- نوع ثابت: `spsc`، `mpsc`، `mpmc` در زمان کامپایل پیاده‌سازی صف، کاردینالیت تولید و مصرف و رگستر انتظار را تعیین می‌کنند؛ `Single` و `Multi` نشان می‌دهند دستگیره قابل کلون و اشتراک بین‌رشته‌ای است یا نه.
- تعامل انتهای مسدود و ناهمگام: چهار ترکیب ساخت، فرستادن/دریافت مسدود، ناهمگام و ترکیبی را پوشش می‌دهند؛ `into_async` و `into_blocking` مستقیماً مالکیت هسته را منتقل می‌کنند و داده کپی نمی‌شود.
- کانال یکبار مصرف با یک بار خواندن-نوشتن اتمی: `oneshot` از پرچم‌های خروج فرستنده و گیرنده برای تعیین مالکیت هسته استفاده می‌کند؛ دورِ انجام‌شده در سمت گیرنده عملیات اتمی ندارد؛ `OneshotPool` هسته را استفاده مجدد می‌کند تا از تخصیص تکراری پرهیز شود.
- پخش بستن: `NullQueue` پیامی حمل نمی‌کند، تنها خبر بستن همه فرستنده‌ها را پخش می‌کند؛ `CloseHandle` قابل کلون است؛ رها شدن آخرین دستگیره یا `close` صریح، گیرنده را بیدار می‌کند.
- گروه انتظار فشرده: `WaitGroup` بیت انتظار، تعداد گارد و شمارنده مالک را در یک کلمه اتمی 64 بیتی فشرده می‌کند؛ `guard` و تخریب گارد هر کدام یک به‌روزرسانی اتمی انجام می‌دهند؛ `InlineWaitGroup` را می‌توان مستقیماً جاسازی کرد.
- پرایموت‌های مسیریابی: `Select` با بیت‌مپ تا 64 کانال رویداد رسیدن را ثبت می‌کند، پس از عبور از این حد، کلمه‌های سرریز را به‌طور موردنیاز متصل می‌کند و انتظار مسدودکننده و ناهمزمان را پشتیبانی می‌کند؛ هنگام هم‌تیپ بودن اسلات‌های فعال، اسکن یک دور کامل در تابع تک‌شکل انجام می‌شود. `TypedSelect` نوع گیرنده را در امضا ثابت می‌کند، در زمان اجرا از همان مسیریابی چرخشی `Select` پیروی می‌کند و صرفاً با پارامتر نوع در زمان کامپایل، گیرنده‌های ناهم‌تیپ را رد می‌کند؛ `Multiplex` بر اساس وزن هر کانال، کانال‌های هم‌ساختار را تخلیه می‌کند.
- کانال هم‌رشته: `*_local_async` انتهای `!Send` برمی‌گرداند؛ کامپایلر تضمین می‌کند هر دو انتها در یک رشته باقی بمانند، بنابراین هسته همه نرده‌های بیداری بین‌هسته‌ای را غیرفعال می‌کند.
- پروتکل بیداری را بر اساس پلتفرم و ظرفیت انتخاب کنید: هنگام ساخت پایانه‌های بین‌رشته‌ای، پروتکل بر اساس `barrier::light_barrier_free()` و ظرفیت تعیین می‌شود؛ در Linux، `membarrier` برای تسریع ثبت شده است، در Windows پایانه‌های پراظرفیت و بی‌مرز از پروتکل نامتقارن «مسیر داغ با صفر پرده سخت‌افزاری + یک بار تازه‌سازی سطح‌فرایند در سمت مکث» پیروی می‌کنند، ظرفیت پایین (`cap <= ASYNC_SC_MAX_BOUND`، 256) و سایر پلتفرم‌ها SC متقارن را حفظ می‌کنند، به `shared::async_sc_bounded` مراجعه کنید.
- یکپارچگی اختیاری زمان اجرا: با فعال‌سازی `rt`، بیداری هم‌هسته به‌صورت 0 اتمی LIFO در صف قرار می‌گیرد، زمان‌بر چرخ 4KB زمان‌سنج را استفاده مجدد می‌کند و با قلاب 1Hz بلوک‌های آزاد صف قطعه‌ای را بازیابی می‌کند.

## دروازه ویژگی‌ها

- ساخت پیش‌فرض (ویژگی خالی): کانال‌ها، پایانه‌های مسدود و ناهمگام، مسیریابی، گروه انتظار، کانال یک‌بارمصرف و پخش بستن
- `rt` (غیرپیش‌فرض): معرفی [hio_exec](https://docs.rs/hio_exec)؛ افزودن `send_timeout` و `recv_timeout` به پایانه‌های ناهمگام، به‌هم‌راه `select_timeout_async`، `recv_timeout_async`، `bind_ui_wake`، `register_reclaim`، `TrimSpare` و دروازه بیداری UI
- `spin-stats` (غیرپیش‌فرض): شمارنده انتخاب‌گر محلی‌رشته (`spin_stat::Stats`، `take` و `record_*`) و بازفرست `hio_queue/spin-stats`؛ مسیریاب تعداد کشف‌های جایگاه را به‌ازای هر رشته ثبت می‌کند؛ وقتی به‌صورت پیش‌فرض غیرفعال باشد، هزینه شمارش صفر است

ماژول `rt` خود `pub(crate)` است و به‌صورت خارجی در دسترس قرار نمی‌گیرد؛ پس از فعال‌سازی، تنها از طریق ریشهٔ crate نماد `TrimSpare` را خروجی می‌دهد و دروازهٔ بیدارباش UI از طریق ماژول `ui_wake` و `ChanUiGate` در دسترس است.

انتهای ناهمگام به `rt` وابسته نیست: `send` و `recv` future بدون جعبه‌بندی تولید می‌کنند، `send_with_timer` و `recv_with_timer` هر future زمان‌سنج دلخواه را می‌پذیرند.

## چیدمان فایل‌ها

- `src/lib.rs`: اعلام ماژول‌ها، باز-خروجی انواع انتها و خطا، و trait یکپارچه `BlockTx`، `BlockRx`، `AsyncTxOp`، `AsyncRxOp`.
- `src/error.rs`: انواع خطای عملیات کانال و زمان‌بر.
- `src/block_tx.rs`: انتهای ارسال مسدود `Tx`، `MTx` و `WeakTx`.
- `src/block_rx.rs`: انتهای دریافت مسدود `Rx`، `MRx`، `WeakRx` و نمای تکرارکننده.
- `src/async_tx.rs`: انتهای ارسال ناهمگام `AsyncTx`، `MAsyncTx` و future ارسال بدون جعبه‌بندی `SendFut`.
- `src/async_rx.rs`: انتهای دریافت ناهمگام `AsyncRx`، `MAsyncRx` و future دریافت بدون جعبه‌بندی `RecvFut`.
- `src/local.rs`: انتهای هم‌رشته `LocalTx`، `LocalRx` و future `!Send` `LocalSendFut`، `LocalRecvFut`.
- `src/spsc.rs`: سازنده تک‌تولیدکننده تک‌مصرف‌کننده، به‌علاوه مستعارهای نوع `Ring`، `One`، `Seg`.
- `src/mpsc.rs`: سازنده‌های چندتولیدکننده و تکمصرف‌کننده، و اسمای مستعار انواع `Ring`، `One`، `Seg`، `SegFifo`، `Null`.
- `src/mpmc.rs`: سازنده‌های چندتولیدکننده و چندمصرف‌کننده، و اسمای مستعار انواع `Ring`، `One`، `Seg`، `SegFifo`، `Null`.
- `src/flavor.rs`: تعریف انواع ثابت `Flavor`، `FlavorMp`، `FlavorMc`، `FlavorSelect`، `Single`، `Multi`.
- `src/shared.rs`: هسته `ChanShared`، که با خط کشش‌محل 128 بایتی صف و شمارنده ارجاع سرد را از هم جدا می‌کند.
- `src/wait/`: ثبت‌نامدهٔ انتظار `WaitReg`، گرهٔ مسدودکنندهٔ `BlockNode`، گرهٔ ناهمگام `WaitNode` قابل تثبیت در آینده و `SingleWait` درون‌خطی.
- `src/wait_multi.rs`: رگستر چندانظار `MultiWait`.
- `src/select/`: `Select`، `SelectMode`، `SelectToken` و `SelectRx`، شامل ورودی ناهمگام و پیاده‌سازی اسلات.
- `src/typed.rs`: پوسته‌ی هم‌تیپ `TypedSelect` و `TypedToken` برای `Select`؛ با پارامتر نوع، گیرنده را در زمان کامپایل ثابت می‌کند.
- `src/sel_state.rs`: نقشه بیتی رسیدن بدون قفل و حالت انتظار مشترک `Select` و `Multiplex`.
- `src/mux.rs`: تخلیه دسته‌ای وزن‌دار `Multiplex`، `Mux` و `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: کانال یکبار مصرف `OneshotTx`، `OneshotRx` و استخر هسته `OneshotPool`.
- `src/null.rs`: صف پخش بستن بدون بافر `NullQueue` و `CloseHandle`.
- `src/wg.rs`: `WaitGroup`، `InlineWaitGroup` و `WaitGuard`.
- `src/stream.rs`: راهنمای مسابقه زمان‌سنجی و حالت پالس قابل استفاده مجدد `AsyncStream`، `AsyncSink`.
- `src/rt.rs`: ماژول خصوصی زیر ویژگی `rt`، که `TrimSpare` و قلاب بازیابی بلوک‌های متروکه را فراهم می‌کند؛ تنها از طریق ریشهٔ crate نماد `TrimSpare` را خروجی می‌دهد.
- `src/ui_wake.rs`: `ChanUiGate` دروازهٔ بیدارسازیِ تک‌لبهٔ رابط کاربری در ویژگی `rt` است که `SleepGate` را از [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) دوباره به‌کار می‌بندد.
- `src/spin_stat.rs`: ماژول شمارش انتخاب‌گر محلی‌رشته زیر ویژگی `spin-stats` (`Stats`، `take` و `record_*`).
- `examples/basic.rs`: نمایش کامل مسیریابی مسدود و تبدیل مسدود به ناهمگام.
- `examples/typed_select.rs`: نمایش مسیریابی مسدود `TypedSelect` برای کانال‌های هم‌نوع.
- `examples/mem_audit.rs`: آمار حافظه ثابت کانال‌های آزاد، گزارش رویدادهای تخصیص در سه بخش: ساخت، ارسال تکی و پس از تخلیه.

## استفاده و رابط

مثال کامل زیر متناظر با `examples/basic.rs` است:

```rust
//! نمایش ترکیب کانال مسدود و ناهمگام hio_chan، مسیریابی Select و زمان‌بر rt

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
  // 1. MPSC مسدود و Select چندکاناله بین‌رشته‌ای سیستم‌عامل.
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

  // 2. تولیدکننده مسدود -> گیرنده ناهمگام hio_exec، با زمان‌بر 4KB چرخ زمان‌سنج.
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

نمایش دو خط خروجی می‌دهد: `blocking select received: ["alpha", "beta"]` (ترتیب به ترتیب دو رشته تولیدکننده بستگی دارد) و `hybrid async value: 42`. بخش دوم نیاز به فعال‌سازی ویژگی `rt` دارد.

### سازنده‌ها

`hio_chan::spsc`، `mpsc`، `mpmc` هر کدام توابع زیر را صادر می‌کنند:

- `bounded_block(cap)`: حلقه محدود، انتهای ارسال مسدود و انتهای دریافت مسدود.
- `bounded_async(cap)`: حلقه محدود، انتهای ارسال ناهمگام و انتهای دریافت ناهمگام.
- `bounded_block_async(cap)`: حلقه محدود، انتهای ارسال مسدود و انتهای دریافت ناهمگام.
- `bounded_async_block(cap)`: حلقه محدود، انتهای ارسال ناهمگام و انتهای دریافت مسدود.
- `one_block()`، `one_async()`: صف تحویل با ظرفیت 1.
- `unbounded_block()`، `unbounded_async()`: صف قطعه‌ای نامحدود.
- `unbounded_block_fifo()`، `unbounded_async_fifo()`: نسخه FIFO سراسری صف قطعه‌ای نامحدود (`SegFifo`)، ترتیب دریافت را بر اساس شماره بلیت برای همه تولیدکننده‌ها و حتی پس از جابه‌جایی دستگیره بین رشته‌ها تضمین می‌کند؛ هزینه این است که چند تولیدکننده یک خط بلیت را به اشتراک می‌گذارند. `mpmc` و `mpsc` هر دو ارائه می‌دهند.
- `bounded_local_async(cap)`، `one_local_async()`، `unbounded_local_async()`: کانال هم‌رشته `spsc` و `mpsc`، `LocalTx` و `LocalRx` برمی‌گردانند.
- `mpsc` و `mpmc` همچنین `null_block()`، `null_async()` ارائه می‌دهند: کانال پخش بستن، `CloseHandle` و انتهای دریافت برمی‌گردانند.
- `build(flavor)`، `build_sc(flavor, rx_sc, tx_sc)` و `new::<F, S, R>()`: ساخت سرانه از `Flavor` سفارشی؛ `build_sc` پروتکل بیدارباش را در هر دو سر اجباری می‌کند.

سازنده‌ها نام مستعار جفت سرانه را بازمی‌گردانند: `BlockPair<F>`، `AsyncPair<F>`، `BlockAsyncPair<F>` و `AsyncBlockPair<F>`؛ افزون بر این، `spsc` و `mpsc` دارای `LocalPair<F>` هم‌رشته هستند.

`Seg` در `mpsc::unbounded_block()`، `mpsc::unbounded_async()` و `mpsc::unbounded_local_async()` صف نامحدودی است که بر اساس رشته تولیدکننده لانه‌ای است: ارسال درون یک رشته تولیدکننده به‌صورت دقیق FIFO است، اما بین تولیدکننده‌های مختلف تضمین ترتیبی وجود ندارد. تقسیم‌بندی بر اساس رشته نه دستگیره ارسال است، بنابراین پس از جابه‌جایی یک دستگیره `MTx`، `MAsyncTx` به رشته دیگر، پیام‌های قبلی همان دستگیره ممکن است دیرتر از پیام‌های رشته جدید دریافت شوند. اگر پس از جابه‌جایی بین‌رشته‌ای همچنان ترتیب تک‌دستگیره را نیاز دارید، آن دستگیره را روی یک رشته ثابت نگه دارید یا ارسال را خودتان همگام کنید.

برای ترتیب سراسری از `mpsc::unbounded_block_fifo()` یا `mpsc::unbounded_async_fifo()` (`SegFifo`) استفاده کنید: زنجیره بلیت تکی را حفظ می‌کند، گیرنده پیام‌های همه تولیدکننده‌ها را به ترتیب ارسال می‌بیند، جابه‌جایی دستگیره بین رشته‌ها هم ترتیب را برهم نمی‌زند؛ هزینه اینکه چند تولیدکننده برای هر پیام از یک خط کشش‌محل بلیت رقابت می‌کنند و پهنای‌باند با افزایش تعداد تولیدکننده کاهش می‌یابد. وقتی اولویت با پهنای‌باند است و فقط ترتیب درون‌رشته‌ای اهمیت دارد، از `Seg` پیش‌فرض استفاده کنید.

`Seg` در `mpmc::unbounded_block()` و `mpmc::unbounded_async()` نیز بر اساس رشته تولیدکننده لانه‌ای است: 16 لانه مستقل `MpmcSeg` هر کدام چند تولیدکننده و چند مصرف‌کننده را پردازش می‌کنند، مصرف‌کننده بین لانه‌ها اسکن چرخشی انجام می‌دهد. درون یک رشته تولیدکننده FIFO است، بین تولیدکننده‌های مختلف بی‌ترتیب؛ اثر جابه‌جایی دستگیره بین رشته‌ها مانند `mpsc` است. برای ترتیب تک‌دستگیره بین‌رشته‌ای یا ترتیب سراسری بلیت، از `mpmc::unbounded_block_fifo()`، `mpmc::unbounded_async_fifo()` (`SegFifo`) استفاده کنید که به زنجیره تکی `tail`/`head` بازمی‌گردد، هزینه اینکه همه رشته‌ها یک خط بلیت را به اشتراک بگذارند.

16 لانه در دو `Seg` پیش‌فرض هنگام نیاز نصب می‌شوند، هر لانه فقط 1 / 2 بلوک ذخیره کش می‌کند، کانال خالی حدود 1.2 KB (MPSC) و 0.9 KB (MPMC) حافظه ثابت اشغال می‌کند، لانه‌ی تکی `SegFifo` حدود 2.0 KB و 1.4 KB (بار `u64`). لانه‌های استفاده‌نشده بلوک پیام تخصیص نمی‌دهند، پوسته و اولین بلوک فقط هنگام اولین ارسال در هر لانه تولیدکننده نصب می‌شود (برای `u64` پوسته 512 بایت، بلوک 2072 / 1024 بایت)؛ مصرف‌کننده بر اساس نقشه بیتی `used` اسکن می‌کند، یک تولیدکننده در لانه شماره بالا فقط یک لانه بررسی می‌شود. وقتی کانال زیاد است و رشته‌های ارسال کم، `Ring` یا `SegFifo` را ترجیح دهید.

### انتهای مسدود

`Tx` و `MTx` متدهای `try_send`، `send`، `send_timeout`، `send_batch` و `send_batch_vec` را فراهم می‌کنند؛ `Rx` و `MRx` متدهای `try_recv`، `recv`، `recv_timeout`، `recv_batch`، `try_iter` و `iter` را در اختیار دارند.

هر دو انتها `len`، `cap`، `is_empty`، `is_full`، `is_closed`، `tx_cnt`، `rx_cnt` برای استعلام حالت دارند، `into_async` به انتهای ناهمگام تبدیل می‌کند. `downgrade` در `MTx`، `MRx` منجر به `WeakTx`، `WeakRx` می‌شود، دستگیره ضعیف عمر کانال را افزایش نمی‌دهد.

### انتهای ناهمگام

`AsyncTx`، `MAsyncTx`، `AsyncRx` و `MAsyncRx` متدهای `try_send`، `send`، `try_recv`، `recv`، `try_send_batch`، `try_recv_batch` و همچنین `send_with_timer` و `recv_with_timer` را فراهم می‌کنند. پس از فعال‌سازی `rt`، متدهای `send_timeout`، `recv_timeout`، `bind_ui_wake` و `register_reclaim` نیز در دسترس هستند. `downgrade` در `MAsyncTx` و `MAsyncRx` به ترتیب `WeakAsyncTx` و `WeakAsyncRx` را بازمی‌گرداند؛ دستگیره‌های ضعیف عمر کانال را افزایش نمی‌دهند.

`AsyncTx` و `AsyncRx` از جدول ثبتِ تک‌اسلاتِ منتظر استفاده می‌کنند؛ `send`، `recv` و نسخه‌های زمان‌دار آن‌ها قرض انحصاری `&mut self` دارند، بنابراین یک نقطهٔ انتهایی فقط می‌تواند یک `future` معلق داشته باشد. `MAsyncTx` و `MAsyncRx` از جدول ثبتِ چندمنتظره استفاده می‌کنند و همچنان `&self` هستند، پس انتظار هم‌زمان ممکن است.

`AsyncStream` و `AsyncSink` هنگام ساخت، به‌ترتیب `AsyncRx` و `AsyncTx` را قرض انحصاری می‌گیرند (`new(&mut rx)` و `new(&mut tx)`) و وضعیت `future` را بین چرخه‌های بررسی حفظ می‌کنند تا حلقهٔ `select` بتواند بارها ارسال و دریافت را بررسی کند.

### کانال هم‌رشته

وقتی هر دو انتها در یک رشته استفاده می‌شوند، نرده‌های پروتکل بیداری صرفاً هزینه‌اند. سازنده‌هایی مانند `spsc::bounded_local_async`، `mpsc::bounded_local_async` انتهای `LocalTx`، `LocalRx` برمی‌گردانند که `PhantomData<Rc<()>>` آن‌ها باعث می‌شود انتها و futureهای تولیدشده توسط `send`، `recv` همگی `!Send` باشند؛ کامپایلر جابه‌جایی بین‌رشته‌ای را رد می‌کند و هسته بر همین اساس `sc_fence`، `light_barrier` و نرده‌های لبه توقف را رد می‌کند.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// درون یک رشته می‌توان بدون مسدود شدن فرستاد/دریافت کرد؛ در چرخش متناوب هرگز متوقف نمی‌شود.
tx.try_send(1).expect("مکان خالی");
assert_eq!(rx.try_recv().expect("در صف است"), 1);

// هنگام پر بودن حلقه، future ارسال بیداری را ثبت می‌کند و منتظر خروج از صف در سرِ رشته هم‌سطح است.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` توابع `try_send`، `send`، `try_send_batch` و استعلام حالت ارائه می‌دهد، `LocalRx` توابع `try_recv`، `recv`، `try_recv_batch` و استعلام حالت ارائه می‌دهد. `LocalTx` در `mpsc` قابل `clone` در همان رشته است، `LocalTx` در `spsc` قابل کلون نیست.

انتهای هم‌رشته فرستادن/دریافت مسدود، `into_blocking`، دستگیره ضعیف، ثبت `Select` و `register_reclaim` ارائه نمی‌دهد: این رابط‌ها هسته را به رشته دیگر می‌سپارند یا مرز بین‌رشته‌ای ایجاد می‌کنند که با پیش‌فرض بدون نرده در تعارض است.

### پروتکل بیداری

برای نقاط انتهایی میان‌رشته‌ای دو مسیر برای بستن لبه‌های دکر وجود دارد؛ هنگام ساخت بر اساس پلتفرم و ظرفیت یکی انتخاب می‌شود (`shared::async_sc` / `shared::async_sc_bounded`؛ نقاط انتهایی بلوکنده و نابلوکنده هر دو یک قاعده را دنبال می‌کنند و فقط در ساخت ترکیبی، نقطهٔ انتهایی بلوکنده به سمت نامتقارن ثابت می‌شود):

- نامتقارن: در مسیر داغ تولیدکننده فقط `light_barrier` انجام می‌دهد، وقتی Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (یا Windows) ثبت شده باشد، آن `compiler_fence` است، یعنی صفر نرده سخت‌افزاری به ازای هر پیام؛ سمت توقف یک بار `heavy_barrier` سطح فرآیند (`SYS_membarrier` / `FlushProcessWriteBuffers`) پرداخت می‌کند.
- متقارن SC: هر دو انتها یک بار `fence(SeqCst)` بین انتشار و کشف اجرا می‌کنند، حدود 7.5 ns به ازای هر پیام، اما توقف نیازی به تازه‌سازی سطح فرآیند ندارد.

طرح نامتقارن در هر پیام دو فنج صرفه‌جویی می‌کند؛ هزینه فقط هنگام پارکینگ واقعی اعمال می‌شود. وقتی نرخ پارکینگ پایین باشد، سریع‌تر است (در سناریوهای سررسید −25٪ تا −44٪)، ولی وقتی پارکینگ پرتراکم باشد، ۱.۵ تا ۱.۶ برابر عقب می‌ماند (شکل پیونگ‌پانگ با ظرفیت ۱). پس مقدار پیش‌فرض انتهای محدود: `cap <= ASYNC_SC_MAX_BOUND` (256) از SC می‌رود، `cap > 256` و انتهای نامحدود از پروتکل نامتقارن پیش‌فرض پلتفرم؛ `Multiplex` هر جریان را بر اساس ظرفیت خودش انتخاب می‌کند. سناریوهای `chan/rt_*_park` ردیف مقایسه‌ای `_asym` دارند، سناریوهای `chan/rt_*_b100` ردیف مقایسه‌ای `_sc` دارند، و `./tool/benchGuard.js` با نسبت میانی این‌ها دو سر این قانون را نگه می‌دارد.

### مسیریابی

`Select::new(mode)` یک انتخابگر ایجاد می‌کند؛ `add` مقدار `Result<usize, SelectError>` را برمی‌گرداند که در صورت موفقیت شمارهٔ اسلات را شامل است. `remove` ثبت را لغو می‌کند و `active_cnt` تعداد کانال‌های ثبت‌شده را می‌شمارد. یک نقطهٔ انتهایی دریافتیِ واحد حداکثر یک اسلات در انتخابگر اشغال می‌کند و نقاط انتهایی دریافتیِ تک‌منتظره (SPSC/MPSC) در هر لحظه فقط به یک انتخابگر متصل می‌شوند. نقض هر یک از این قیود، `SelectError::AlreadySelected` برمی‌گرداند و اتصال قبلی بدون تغییر باقی می‌ماند. نقاط انتهایی دریافتیِ چندمنتظره (MPMC) را می‌توان بین چند انتخابگر به‌اشتراک گذاشت. انتخابگر حداکثر `sel_state::SLOT_CAP` اسلات ثبت می‌کند؛ در صورت تجاوز، `add` مقدار `SelectError::Full` را برمی‌گرداند. `add`ِ ردشده بیت‌مپ آماده‌ها را تغییر نمی‌دهد و هزینهٔ ثبت به تعداد کانال‌های ثبت‌شده بستگی ندارد.

انتظار مسدود از `try_select`، `select`، `select_timeout` استفاده می‌کند؛ انتظار ناهمگام از `select_async`، `select_with_timer`، `select_timeout_async` (که در `rt` چرخ زمان‌سنج را استفاده مجدد می‌کند). `Rr`، `Rand`، `Bias` در `SelectMode` ترتیب اسکن را وقتی چند کانال هم‌زمان آماده هستند تعیین می‌کنند.

`SelectToken::slot_idx` شماره اسلات را می‌خواند، `recv` پیام را از گیرنده متناظر می‌گیرد؛ اگر token مصرف نشود و تخریب شود، اسلات رزروشده آزاد می‌شود.

`state` شیء `sel_state::SelState` را که انتخابگر با کانال‌ها به‌اشتراک می‌گذارد، برمی‌گرداند؛ رشته‌های دیگر می‌توانند با آن وضعیت انتظار را مشاهده کنند (`is_waiting_sc`)، زیرا خود انتخابگر میان‌رشته‌ای نیست.

وقتی نوع چندین پایانه گیرنده یکسان باشد، می‌توان از `TypedSelect` استفاده کرد: این‌گونه نوع پایانه گیرنده را در امضا ثابت می‌کند و در زمان اجرا همان `Select` با `SelectMode::Rr` است؛ جایگاه‌ها، نقشه بیتی، اسکن هم‌نوع و پروتکل بیداری کاملاً یکسان هستند؛ پارامتر نوع فقط وظیفه رد پایانه‌های گیرنده با نوع متفاوت را در زمان کامپایل دارد. رابط با `Select` یکسان است: `add`، `remove`، `active_cnt`، `try_select`، `select`، `select_timeout`، `select_async`، `select_with_timer`؛ زیر `rt` علاوه بر آن‌ها `select_timeout_async` نیز وجود دارد. `TypedToken::slot_idx` جایگاه را می‌دهد و `recv(&R)` پیام را دریافت می‌کند.

نمایش زیر متناظر با `examples/typed_select.rs` است:

```rust
//! نمایش استفاده از `TypedSelect` با نوع ثابت روی کانال‌های هم‌نوع.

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

`Multiplex::new()` یک مولاکسور چندجریان هم‌ساختار ایجاد می‌کند، `bounded_tx`، `bounded_tx_with_weight` انتهای ارسال را وصل کرده و `MTx` برمی‌گردانند. تخلیه مسدود از `try_recv`، `recv`، `recv_timeout` استفاده می‌کند، تخلیه ناهمگام از `recv_async`، `recv_with_timer`، `recv_timeout_async` (در `rt` چرخ زمان‌سنج را استفاده مجدد می‌کند). هر کانال در هر دور حداکثر به اندازه وزن پیام تخلیه می‌کند، `DEFAULT_WEIGHT` برابر 128 است.

### کانال یکبار مصرف

`oneshot::channel()` مقدار `(OneshotTx, OneshotRx)` را برمی‌گرداند. فرستنده `send(self, val)` فقط یک‌بار قابل فراخوانی است؛ گیرنده با `try_recv`، `recv`، `recv_timeout` خواندن مسدودکننده انجام می‌دهد، یا مستقیماً به‌عنوان `Future` یا با فراخوانی `recv_with_timer` انتظار ناهمگام داشته باشد؛ پس از فعال‌سازی `rt`، `recv_timeout_async` و `bind_ui_wake` در دسترس است.

`OneshotPool::new(cap)` حداکثر `cap` هسته را کش می‌کند، `channel()` یکی را دریافت و پس از اتمام برمی‌گرداند، درخواست‌های بعدی با اولویت هسته‌های کش‌شده استفاده مجدد می‌کنند.

### پخش بستن

`mpsc::null_block()`، `mpsc::null_async()`، `mpmc::null_block()`، `mpmc::null_async()` `CloseHandle` و انتهای دریافت برمی‌گردانند.

`CloseHandle` قابل کلون‌کردن است؛ `tx_cnt` تعداد دستگیره‌های باقی‌مانده را برمی‌گرداند و `close` دستگیرهٔ فعلی را صریحاً مصرف می‌کند. `is_closed` در دستگیرهٔ ارسال‌کننده گزارش می‌دهد که آیا همهٔ نقاط انتهایی دریافتی خارج شده‌اند یا خیر. با آزاد شدن آخرین دستگیره، `recv` در نقطهٔ انتهایی دریافتی با خطای بستن بازگشت می‌کند.

### گروه انتظار

`WaitGroup::new`، `with_data`، `with_threshold` گروه انتظار را می‌سازند؛ `guard` یک `WaitGuard` تولید می‌کند و هنگام تخریب گارد، شمارنده یک واحد کم می‌شود؛ `set_threshold` آستانه بیداری را به‌صورت پویا تنظیم می‌کند؛ `cnt`، `is_ready`، `data`، `wait`، `wait_timeout`، `wait_async` برای پرسش و انتظار؛ پس از فعال‌سازی `rt`، `bind_ui_wake` نیز در دسترس است.

`InlineWaitGroup` آستانه را با عمومی ثابت تعیین می‌کند، `add`، `done`، `done_many`، `cnt`، `is_ready`، `wait`، `wait_timeout` ارائه می‌دهد، خودش را می‌توان در ساختار جاسازی کرد.

### اندازه‌گیری حافظه

`examples/mem_audit.rs` تخصیص‌دهنده شمارنده را نصب می‌کند، برای هر کانال سه رویداد دقیق تخصیص توده را چاپ می‌کند: پس از ساخت، پس از ارسال یک پیام، و بلوک‌های ذخیره باقی‌مانده پس از تخلیه.

```sh
cargo run -p hio_chan --example mem_audit
```

بخش درون‌خطی به‌صورت جداگانه با `size_of` چاپ می‌شود. حلقه محدود و بلوک پیام عمدتاً بخش توده است، دستگیره و آرایه لانه‌های لوله‌ای عمدتاً بخش درون‌خطی است.

### عملیات و خطاهای یکپارچه

`BlockTx`، `BlockRx`، `AsyncTxOp`، `AsyncRxOp` اجازه می‌دهند کد عمومی انتهای هم‌نوع را به‌صورت یکپارچه پردازش کند.

خطاها بر اساس عملیات تمایز دارند: `TrySendErr` شامل `Full`، `Closed`، `SendErr` یعنی همه گیرنده‌ها بسته‌اند، `SendTimeoutErr` شامل `Timeout`، `Closed`، `TryRecvErr` شامل `Empty`، `Closed`، `RecvErr` یعنی همه فرستنده‌ها بسته‌اند، `RecvTimeoutErr` شامل `Timeout`، `Closed`. همه خطاهای ناکامی ارسال با `into_inner` پیام را بازیابی می‌کنند.

## جزئیات ارزیابی عملکرد

${ ./bench/detail.md }
