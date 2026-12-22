# hio_mesh

لایهٔ ارتباط بین‌هسته‌ای درون زمان‌ساز hio، هدف‌گرفته برای هسته‌های مشترک حافظه و زمان‌سازهای محصورشده به رشته. برای هر جفت هسته، یک کانال جهت‌دار با تولیدکنندهٔ یکتا و مصرف‌کنندهٔ یکتا نگه داشته می‌شود، برای هر هسته یک صندوق دریافت که تولیدکننده‌های خارجی می‌توانند هم‌زمان در آن بنویسند، و با لبهٔ خواب بیداریِ بین‌هسته‌ای هماهنگ می‌شود.

در لایهٔ بالای کانال‌ها و صندوق‌های ورودی، سه زیرسیستم تعریف می‌شود: `SockDispatcher` سوکت‌های نامربوط دریافت‌شده از سمت گوش‌دهنده را بر اساس بار به هسته‌های مختلف توزیع می‌کند؛ `SpawnHub` برای هر هسته صندوق ورودی می‌سازد و آن را به worker و client تقسیم می‌کند؛ `SpawnClient::spawn_on` آینده‌های `!Send` را برای اجرا به هستهٔ مشخص‌شده ارسال می‌کند؛ `Sharded<T>` برای هر هسته یک نمونهٔ سرویس `!Send` را در رشتهٔ اختصاصی نگه می‌دارد و درگاه فراخوانی میان‌هسته‌ای فراهم می‌کند. `Sharded` مستقیماً از `SpawnInbox` و اسلات بیدارکنندهٔ `WakeSlot` درون هر بخش استفاده می‌کند و از `SpawnHub` یا `WakeMatrix` عبور نمی‌کند. همهٔ این مسیرها صرفاً مالکیت را منتقل می‌کنند و وضعیت وظایف را به اشتراک نمی‌گذارند.

## ویژگی‌های کلیدی

- ماتریس SPSC یک‌طرفه با تخصیص تنبل: `MeshSpscMatrix::new(core_cnt, ring_cap)` فقط `core_cnt²` سرور `CachePad<LazySpscRing<T>>` را تخصیص می‌دهد و آرایهٔ اسلات‌ها در اولین نوشتن تخصیص می‌یابد. جفت‌های جهت‌دارِ بی‌ارتباط و قطری‌های بی‌استفاده فضای اسلات اشغال نمی‌کنند. `CachePad` در x86_64 و aarch64 به‌صورت ۱۲۸ بایتی هم‌راستا می‌شود، بنابراین جفت‌های جهت‌دارِ همسایه بر یکدیگر خطِ حافظه‌پوش را رقوب نمی‌کنند. ماتریس از نوع `!Sync` است، `split` برای هر هسته یک `CoreEndpoint` یکتا برمی‌دارد؛ پایانه از نوع `Send` ولی `!Sync` است و تضمین می‌کند که هر حلقه فقط یک رشتهٔ تولیدکننده و یک رشتهٔ مصرف‌کننده دارد.
- صندوق ورودی MPSC چندتکه و بدون جعبه: `MpscInbox<T>` مقادیر را مستقیماً با `hio_queue::MpscSeg<T>` ذخیره می‌کند؛ پیش از اولین ورود به صف تخصیصی صورت نمی‌گیرد و در جریان پایدار، بلوک‌های ۶۴ اسلاتی بازنشانی شده و دو بلوک یدکی نگه داشته می‌شوند، بنابراین دیگر برای هر پیام جعبه‌بندی انجام نمی‌شود. هنگام ورود به صف، ابتدا `pending_cnt.fetch_add(1, Release)` اجرا و سپس مقدار نوشته می‌شود؛ بازرسی مجدد در لبهٔ خوابیدن، عناصر در حال انتشار را از دست نمی‌دهد؛ `try_pop` پس از استخراج `fetch_sub(1, Release)` را اجرا می‌کند و در مواجهه با عنصری که جای آن گرفته شده اما هنوز منتشر نشده، عقب‌نشینی می‌کند به‌جای چرخش بیهوده؛ `trim_spare` می‌تواند بلوک‌های یدکی را بازگرداند. دستگیره‌های تولیدکنندهٔ `MpscPush<'_, T>` و `InboxTx<T>` قابلیت `Sync` را پیاده‌سازی می‌کنند تا چند تولیدکننده بتوانند نوشتن را به‌اشتراک بگذارند؛ `InboxRx<T>` و `MpscInbox` نیز از طریق اسلات بیدارکنندهٔ تک‌بایتی بدون قفل `InboxWaker`، روش‌های `recv_async` و `drain_async` بدون پرسش را فراهم می‌کنند.
- بیداری لبهٔ خواب: `CoreWakeGate<R>` با چهار حالت `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_PENDING` و `CORE_NOTIFIED` هر دو سوی را هماهنگ می‌کند؛ ماشین حالت از `hio_queue::SleepGate` بهره می‌گیرد و با اجرایی‌ساز و اجزای دیگر hio یک لبهٔ دکرری یکپارچه می‌بندد. تولیدکننده ابتدا پیام را منتشر، پس از اجرای `light_barrier` حالت را می‌خواند؛ تنها لبهٔ باریک `CORE_SLEEPING -> CORE_PENDING` فراخوانی `RemoteWake` به درون هسته را انجام می‌دهد، و پس از پذیرش توسط پس‌موقع `CORE_NOTIFIED` قرار می‌گیرد. تولیدکننده‌ای که به `CORE_PENDING` برخورد می‌کند، منتظر تعیین‌شدن این درخواست مانده و درخواستی که رسیده نیست را «اطلاع‌رسانی‌شده» نمی‌شمارد؛ در شکست بیداری، لبه به `CORE_SLEEPING` بازمی‌گردد و تولیدکنندهٔ بعدی (یا تکرار فراخوان) بیداری را دوباره آغاز می‌کند. مصرف‌کننده `prepare_sleep` ابتدا وارد حالت خواب می‌شود (این عمل همراه با خالی‌کردن پیش‌بُفر نوشتن کل‌فراینده است)، سپس صف را بازبینی می‌کند، و تنها در صورتی که واقعاً کاری نباشد، تعلیق مجاز است؛ پس از بازگشت از تعلیق، `finish_sleep` فراخوانی می‌شود. `WakeMatrix<R>` برای هر هسته یک دروازهٔ مستقلِ هم‌ترازِ خط حافظه‌سانده نگه می‌دارد؛ با `new` به‌طور مستقل قابل ساخت است و با `new_with_state` می‌توان `CoreState` اجرایی‌ساز را به اشتراک گذاشت.
- اجرای ازراه‌دور آینده‌های `!Send`: محدودیت‌های `SpawnClient::spawn_on` عبارتند از `F: AsyncFnOnce() -> T + Send + 'static` و `T: Send + 'static`؛ محیط closure و خروجی باید میان رشته‌ها قابل انتقال باشند، اما آینده‌ای که closure در هستهٔ هدف می‌سازد می‌تواند `!Send` باشد و `Rc`، `Cell` یا `RefCell` در خود نگه دارد. هستهٔ هدف پس از ورود رشته به `CoreContext`، closure را اجرا می‌کند و با `try_spawn_local` آینده را زمان‌بندی می‌کند؛ panicها گرفته شده و به `MeshError::TaskPanicked` تبدیل می‌شوند. نتیجه از طریق `RemoteJoinHandle<T>` بازگردانده می‌شود؛ این دستگیره بر پایهٔ کانال تک‌ارزشی بدون قفل `hio_queue::Oneshot` ساخته شده و هنگام انتشار نتیجه توسط هستهٔ هدف هیچ قفلی اعمال نمی‌شود. انتظار می‌تواند در هستهٔ مبدأ، هستهٔ سوم یا یک اجرابری خارجی انجام شود؛ دور انداختن دستگیره صرفاً انتظار را لغو می‌کند و وظیفه را لغو نمی‌کند. وظیفه ابتدا وارد صف می‌شود و سپس بیدار می‌شود؛ بنابراین `spawn_on` مقدار `(RemoteJoinHandle<T>, Result<()>)` را برمی‌گرداند: لایهٔ بیرونی صرفاً نشان می‌دهد که وظیفه هنوز وارد صف نشده و لایهٔ درونی نتیجهٔ بیدارکردن وظیفهٔ واردشده را گزارش می‌کند. در صورت شکست بیدارکردن، `MeshError::WakeFailed` بازگردانده می‌شود؛ وظیفه همچنان در صندوق ورودی باقی می‌ماند و دستگیره معتبر است. فراخواننده می‌تواند با `SpawnClient::notify` بیدارکردن را دوباره امتحان کند و سپس عادی دستگیره را await کند تا نتیجه را دریافت کند؛ نیازی به ارسال مجدد نیست و نتیجه نیز از دست نمی‌رود.
- کانتینر تقسیم‌شدهٔ متقارن: `Sharded<T>` برای هر هسته یک نمونهٔ سرویس `!Send` را در رشتهٔ اختصاصی می‌سازد؛ `invoke_on` / `invoke_on_all` / `map_reduce` فراخوانی‌های میان‌هسته‌ای انجام داده و نتایج را جمع‌آوری می‌کنند و `stop` ابتدا وظایف را خالی کرده و سپس تک‌تک بازیافتشان می‌کند. `invoke_on` تنها یک بار بیدارکردن ارسال می‌کند: پس از نوشتن وظیفه در `SpawnInbox` مربوط به آن بخش، بیدارکنندهٔ ریشهٔ خودِ بخش همزمان Future هدف را علامت‌گذاری و حلقه را بیدار می‌کند؛ حلقهٔ بخش و سیگنال توقف از یک اسلات بیدارکنندهٔ داخلی بدون قفل به نام `WakeSlot` استفاده می‌کنند؛ هنگام جایگزینی بیدارکنندهٔ قدیمی، فقط جعبهٔ قدیمی به لیست بازنشستگان متصل می‌شود و آزادسازی آن پس از ویرایش اسلات انجام می‌شود. ورودی راه‌اندازی سه سطح دارد: `start_with` با پارامتر واحد راه‌اندازی می‌شود، `start_with_arg` پارامترهای اختصاصی هر هسته را می‌پذیرد، `start_with_enter` پس از ایجاد درایور، نگهبان ورودی‌ای نصب می‌کند که تا زمان خروج همراه رشتهٔ کاری باقی می‌ماند و `init` و همهٔ فراخوانی‌ها را پوشش می‌دهد؛ `start_with_enter_tick` نیز باعث می‌شود اجرابری بخش از مقیاس زمان‌سنج زمان فراخواننده استفاده کند. `core_cnt`، `stop` و `stop_blocking` به‌ترتیب تعداد بخش‌ها و بستن ناهمزمان یا همزمان را گزارش می‌دهند.
- توزیع سوکت: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` تعداد هسته‌ها، ظرفیت حلقه، ماتریس بیدارکننده و سیاست انتخاب را ثابت نگه می‌دارد؛ `split` برای هر هسته یک `SockCorePort`، یک `Arc<CoreLoadTable>` اشتراکی و یک `Arc<WakeMatrix<R>>` فراهم می‌کند. `CoreLoadTable` برای هر هسته یک `AtomicU32` با هم‌ترازی خط کش‌کش دارد؛ `SelectPolicy::PowerOfTwo` تنها دو خواندن شل انجام داده و در زمان ثابت هدف را انتخاب می‌کند، `RoundRobin` از شمارندهٔ خصوصی هر درگاه استفاده می‌کند و `LeastLoaded` به‌صورت خطی اسکن می‌کند؛ منبع تصادفی `fastrand::Rng` است و بذرش توسط فراخواننده تعیین می‌شود. در هر توزیع، ابتدا `OwnedConnGuard::acquire` جای بارگذاری هدف را اشغال می‌کند؛ در صورت پر بودن حلقه، لغو یا بستن، این اشغال به‌طور خودکار و همراه با ویرایش پاکت لغو می‌شود. هستهٔ هدف با `try_recv_from` یا `drain_inbox` یک `AdoptedSock<S>` دریافت می‌کند؛ شمارندهٔ بار تا زمانی که سوکت زنده است حفظ می‌شود و پس از آزادکردن نگهبان، شمارندهٔ آن هسته یک واحد کم شده و اگر اتصال دیگری وجود نداشته باشد، به صفر بازمی‌گردد. `dispatch_to` پیام را مستقیماً به هستهٔ مشخص‌شده ارسال می‌کند و `try_recv_envelope_from` سوکت همراه با نگهبان را در قالب `SockEnvelope<S>` برمی‌گرداند؛ `new_from_remote_li` با استفاده از دستگیره‌های بیدارکنندهٔ هر هسته مستقیماً توزیع‌کننده می‌سازد و `load_table` / `wake_gate` / `has_pending` به رشته‌های کاری امکان بررسی وضعیت را می‌دهند.

## چیدمان پرونده

- `src/lib.rs`: اعلامِ ماژول‌ها، باز-export از ریشهٔ crate، مستندات در سطحِ crate و محدودیت‌های lint سراسری.
- `src/error.rs`: شاخه‌های مختلفِ خطای `MeshError` و نوعِ مستعارِ `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` و سرانتهأ هر هستهٔ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` و دستگیرهٔ تولیدکنندهٔ `MpscPush`.
- `src/wake.rs`: لبهٔ چهارحالهٔ `CoreWakeGate` و `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker` و `RemoteJoinHandle` مبتنی بر `hio_queue::Oneshot`.
- `src/sharded/`: کانتینر تقسیم‌شدهٔ متقارن `Sharded<T>`، شامل صندوق ورودی و اسلات بیدارکنندهٔ هر بخش، دست‌دادن راه‌اندازی، سیگنال توقف و چرخهٔ عمر رشته‌های کاری؛ حد پایین پشتهٔ رشتهٔ کاری با زمان اجرا یکسان است.
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` و `SelectPolicy`.
- `examples/spawn_dispatch.rs`: نمایشِ کاملِ اجرای دورِ future از نوع `!Send` و توزیعِ سوکت بر اساسِ هسته.

## کاربرد و رابط

نمونهٔ کامل و قابل‌اجرایِ زیر متناظر با `examples/spawn_dispatch.rs` است:

```rust
//! اجرای آیندهٔ `!Send` روی هستهٔ کاری و تقسیم‌بندی سوکت‌ها بین هسته‌های mesh.

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// هستهٔ کاریِ اشتقاق‌یافتهٔ دور را دریافت می‌کند.
const SPAWN_CORE: usize = 0;

/// تعداد سوکت‌های واگذارشده به تقسیم‌بند.
const CONN_CNT: usize = 16;

/// تعداد هسته‌های تحت پوشش تقسیم‌بند.
const CORE_CNT: usize = 3;

/// ظرفیت حلقه: هر سوکتِ تقسیم‌شده جا می‌شود، واگرد به‌دلیل صفِ پُر رخ نمی‌دهد.
const RING_CAP: usize = CONN_CNT;

/// بودجهٔ کار و وظیفه برای هر دور رشتهٔ کاری.
const BUDGET: usize = 32;

/// سوکت خطیِ شبیه‌سازی‌شده: `Copy` نیست، بنابراین هنگام تقسیم‌بندی مانند توصیف‌گر واقعی جابه‌جا می‌شود.
struct MockUnboundSock {
  /// شناسهٔ یکتا در جایگزینِ توصیف‌گر پرونده.
  fd_id: usize,
}

/// نشانهٔ قطعیِ طرف مقابل از شناسهٔ سوکت مشتق‌شده.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// دستهٔ بیداری با پشتیبانی از کانال نامحدود.
///
/// بیداریِ صادرشده بین بازبینی خواب و تعلیق در صف می‌ماند، بنابراین
/// رشتهٔ کاری روی اطلاع‌رسانیِ انجام‌شده مسدود نمی‌شود.
#[derive(Clone)]
struct ParkWake {
  /// بیداری رشتهٔ کاریِ معلق.
  tx: Sender<()>,
}

impl ParkWake {
  /// ساخت گیرنده‌ای که رشتهٔ کاری آن را در دست دارد و دستهٔ متناظر.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ساخت دسته برای هسته‌ای که هرگز معلق نمی‌شود.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// بیدارکنندهٔ وظیفهٔ محلی که تعلیقِ رشتهٔ منتظر را برمی‌دارد.
struct ThreadWake {
  /// رشته‌ای که در `block_on` مسدود است.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// راندن `fut` در رشتهٔ فراخواننده تا تکمیل.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// خالی‌کردن کارهای اشتقاق‌یافته و وظایف محلیِ یک هسته تا زمانِ برقرارشدن `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ابتدا کارهای صف‌بندی‌شده را اجرا، سپس زیر پُردهٔ سراسریِ درِ خواب
    // صندوق و صف محلی را بازبینی می‌کند، و سپس تعلیق مجاز می‌شود.
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// اجرای آیندهٔ `!Send` روی `SPAWN_CORE` و انتظار نتیجه.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // گزارش لایهٔ درونی، نتیجهٔ بیدارکردن وظیفهٔ واردشده به صف را اعلام می‌کند؛ حتی اگر نیاز به تلاش مجدد بیدارکردن باشد، دستگیره همچنان معتبر می‌ماند.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // دو متغیر محلی `Rc<Cell>` آینده را `!Send` می‌کند؛ هر دو فقط روی
      // هستهٔ کاری ساخته و استفاده می‌شوند، هرگز روی رشتهٔ فراخواننده.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // رهای رشتهٔ کاریِ معلق تا حلقهٔ آن نشانهٔ توقف را ببیند.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// تقسیم‌بندی سوکتِ شبیه‌سازی‌شده با انتخاب تصادفیِ دوگانه و بررسی رهای بار.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // هستهٔ 0 نقش پذیرنده را دارد: هر سوکت با سیاست
  // تصادفیِ دوگانه انتخاب و از حلقهٔ جهت‌دارِ هستهٔ هدف جابه‌جا می‌شود.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // هر پورت سوکت‌های ارسالی به هستهٔ خودش را خالی می‌کند.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // رهای سوکت‌های پذیرفته‌شده تمام نگهبان‌ها را رها و جدول بار را به صفر می‌رساند.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## زمینهٔ طراحی

دو رویکرد رایج برای ارتباط بین‌هسته‌ای وجود دارد: به‌اشتراک‌گذاری یک صف سراسری، یا ساخت کانال مستقل برای هر جفت هسته. صف سراسری نیازمند همگام‌سازی سراسری است و هرچه هسته بیشتر، رقابت سنگین‌تر؛ کانال مستقل رقابت را محدود به یک جفت هسته می‌کند، اما حافظهٔ اسلات‌های `core_cnt²` حلقه ممکن است بسیار فراتر از حجم واقعی ارتباط باشد. `hio_mesh` خواص بی‌قفل کانال‌های مستقل را حفظ و تخصیص اسلات را تا نخستین نوشتن به تأخیر می‌اندازد: هزینهٔ ثابت تنها `core_cnt²` سر حلقه و `core_cnt` دروازهٔ بیداری است، و هزینهٔ واقعی با جفت‌های جهت‌دارِ فعال رشد می‌کند. جفت هستهٔ بیکار نه اسلاتی تخصیص داده و نه رقابت خط حافظهٔ سنده ایجاد می‌کند.

طراحی لبهٔ خواب بر عدم‌تقارن هزینهٔ دو سوی متمرکز است. تولیدکننده برای هر پیام تنها یک `light_barrier` و یک خوانش حالت اجرا می‌کند؛ هدفِ `CORE_RUNNING` یا `CORE_NOTIFIED` فراخوان سیستمی برنمی‌انگیزد؛ مصرف‌کننده برای هر تعلیق تنها یک `heavy_barrier` اجرا و با بازبینی صف پس از ورود به حالت خواب، پنجرهٔ بیداریِ گم‌شده را می‌بندد. تنها تولیدکننده‌ای که از `CORE_SLEEPING` به `CORE_PENDING` درخواست ثبت می‌کند، بیداریِ پس‌موقع را فراخوانی می‌کند، و پس از پذیرش توسط پس‌موقع `CORE_NOTIFIED` منتشر می‌شود؛ در شکست به `CORE_SLEEPING` بازمی‌گردد و اطلاع‌رسانیِ تولیدکننده‌های بعدی این بیداری را دوباره آغاز می‌کند. تولیدکننده‌ای که به درخواست ثبتِ در حال عبورِ `CORE_PENDING` برخورد می‌کند، تا تعیین‌شدن آن صبر و سپس تصمیم می‌گیرد، بنابراین لبه‌ای که «ثبت‌شده ولی هرگز نرسیده» باشد به‌اشتباه «اطلاع‌رسانی‌شده» شمرده نمی‌شود. دروازه‌ها برای هر هسته خط حافظهٔ سندهٔ مستقلی پر می‌کنند، بنابراین اطلاع‌رسانیِ یک تولیدکننده وضعیت خوابِ هستهٔ مجاور را بی‌اعتبار نمی‌کند.

جای‌گذاریِ سوکت از انتخابِ تصادفیِ دومرتبه‌ای استفاده می‌کند: در هر بار فقط شمارندهِٔ شلِ (relaxed) دو هسته خوانده و سبک‌تر انتخاب می‌شود؛ قفلِ سراسری نیازی نیست و هم‌چنین اسنتاژِ اتمیِ همهِٔ هسته‌ها. شمارنده‌هایِ `CoreLoadTable` هرکدام مستقل هستند و نتیجهِٔ انتخاب فقط یک راهنمایِ جای‌گذاری است نه نقطهِٔ هم‌گام‌سازی؛ صحتِ واقعی توسط `OwnedConnGuard` تضمین می‌شود و پرِ بودنِ حلقه، لغو و بستن در زمانِ تخریبِ پاکت دقیقاً یک بار رزرو را بازگردانی می‌کند. وضعیتِ انتخابگر با پورت در هستهِٔ محلی می‌ماند؛ `PowerOfTwo` و `RoundRobin` در زمانِ ثابت و `LeastLoaded` در اسکنِ خطی عمل می‌کنند.
