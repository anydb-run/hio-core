# hio_mesh

hio رن ٹائم کا کراس کور کومونیکیشن لے، شیئرڈ میموری ملٹی کور اور تھریڈ بائنڈڈ رن ٹائم کے لیے۔ یہ ہر کور جوڑے کے لیے ایک ڈائریکٹڈ سنگل پروڈیوسر سنگل کنزیومر چینل برقرار رکھتا ہے، ہر کور کے لیے ایک ایسا ان باکس برقرار رکھتا ہے جس میں بیرونی پروڈیوسر متوازی لکھ سکتے ہیں، اور سلپ ایج کے ذریعے کراس کور واکنگ کی کوآرڈینیشن کرتا ہے۔

چینل اور ان باکس کے اوپر تین ذیلی نظام فراہم کیے جاتے ہیں: `SockDispatcher` سننے والی جانب سے وصول ہونے والے غیر منسلک سوکٹس کو لوڈ کے مطابق مختلف کورز میں تقسیم کرتا ہے؛ `SpawnHub` ہر کور کے لیے ان باکس قائم کرتا ہے اور انہیں ورکرز اور کلائنٹس میں تقسیم کرتا ہے، جبکہ `SpawnClient::spawn_on` `!Send` فیوچرز کو مقررہ کور پر اجرا کے لیے بھیجتا ہے؛ `Sharded<T>` ہر کور کے لیے مخصوص تھریڈ پر `!Send` سروس انسٹنس کی ایک کاپی رکھتا ہے اور کورز کے درمیان کال کے لیے انٹری پوائنٹس فراہم کرتا ہے۔ `Sharded` براہِ راست ہر شیپ کے اندر موجود `SpawnInbox` اور ویک اپ سلاٹ `WakeSlot` استعمال کرتا ہے، `SpawnHub` یا `WakeMatrix` کے ذریعے نہیں۔ یہ تمام راستے صرف اوونرشپ منتقل کرتے ہیں، ٹاسک اسٹیٹ شیئر نہیں کرتے۔

## بنیادی خصوصیات

- سستِ تخصیص والی ڈائریکٹڈ SPSC میٹرکس: `MeshSpscMatrix::new(core_cnt, ring_cap)` صرف `core_cnt²` `CachePad<LazySpscRing<T>>` ہیڈرز مختص کرتا ہے، سلاٹ اریے پہلی لکھائی پر ہی مختص ہوتے ہیں۔ غیر کام کرنے والے ڈائریکٹڈ جوڑے اور غیر استعمال شدہ ڈائاگونلز کوئی سلاٹ میموری نہیں لیتے۔ `CachePad` x86_64 اور aarch64 پر 128 بائٹ الائنمنٹ پر رکھتا ہے، قریبی ڈائریکٹڈ جوڑے آپس میں کششِ کیش لائن نہیں لیتے۔ میٹرکس `!Sync` ہے، `split` ہر کور کے لیے منفرد `CoreEndpoint` اخراج کرتا ہے؛ اینڈ پوائنٹ `Send` ہے مگر `!Sync` نہیں، یہ یقینی بناتا ہے کہ ہر رینگ میں صرف ایک پروڈیوسر تھریڈ اور ایک کونسمر تھریڈ ہے۔
- شیپ شدہ بے باکس MPSC ان باکس: `MpscInbox<T>` قدریں براہِ راست `hio_queue::MpscSeg<T>` میں محفوظ کرتا ہے؛ پہلی بار قطار میں شامل ہونے سے پہلے کوئی الرٹمنٹ نہیں ہوتی، مستقل ٹریفک میں 64 سلاٹس کے بلاکس کو دوبارہ استعمال کیا جاتا ہے اور دو اضافی بلاکس محفوظ رکھے جاتے ہیں، اس لیے ہر میسج کو الگ باکس میں نہیں ڈالا جاتا۔ قطار میں شامل کرتے وقت پہلے `pending_cnt.fetch_add(1, Release)` کیا جاتا ہے، پھر قدر لکھی جاتی ہے؛ نیند کے کنارے پر دوبارہ جانچ سے جاری کیے جا رہے عناصر چھوٹنے کا امکان نہیں رہتا۔ `try_pop` قدر نکالنے کے بعد `fetch_sub(1, Release)` کرتا ہے؛ اگر کوئی عنصر پہلے سے جگہ بنائے ہوئے ہو مگر ابھی جاری نہ کیا گیا ہو تو وہ خالی چکر لگانے کے بجائے پیچھے ہٹ جاتا ہے، اور `trim_spare` اضافی بلاکس واپس کر سکتا ہے۔ پروڈیوسر ہینڈلز `MpscPush<'_, T>` اور `InboxTx<T>` `Sync` نافذ کرتے ہیں تاکہ متعدد پروڈیوسرز مشترکہ طور پر لکھ سکیں؛ `InboxRx<T>` اور `MpscInbox` ایک بائٹ کے لاک فری ویک اپ سلاٹ `InboxWaker` کے ذریعے زیرو پولنگ `recv_async` اور `drain_async` فراہم کرتے ہیں۔
- سلپ ایج واکنگ: `CoreWakeGate<R>` `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_PENDING`، `CORE_NOTIFIED` چار اسٹیٹس سے دونوں اطراف کی کوآرڈینیشن کرتا ہے، اسٹیٹ مشین `hio_queue::SleepGate` کا دوبارہ استعمال کرتی ہے، ایکسیکیوٹر اور دیگر hio اجزاء کے ساتھ ایک ہی ڈیکر ایج کو بند کرتی ہے۔ پروڈیوسر پہلے پیغام پبلش کرتا ہے، `light_barrier` چلاتے پھر اسٹیٹ پڑھتا ہے؛ صرف `CORE_SLEEPING -> CORE_PENDING` یہ تنگ ایج ہی `RemoteWake` کو کورنل میں داخل کرنے کے لیے کال کرتا ہے، بیک اینڈ قبول کرنے کے بعد ہی `CORE_NOTIFIED` سیٹ ہوتی ہے۔ `CORE_PENDING` سے ٹکرائے پروڈیوسر اس کلیم کے حتمی ہونے کا انتظار کرتے ہیں، نا پہنچی ہوئی کلیم کو نوٹیفائیڈ سمجھتے نہیں ہیں؛ واکنگ ناکام ہونے پر ایج `CORE_SLEEPING` پر واپس کی جاتی ہے، اگلے پروڈیوسر (یا کالر کی ری ٹرائل) سے واکنگ دوبارہ شروع ہوگی۔ کنزیومر `prepare_sleep` پہلے سلپ اسٹیٹ میں داخل ہوتا ہے (یہ عمل خود بخود پوری پروسیس کا رائٹ بافر فلش کرتا ہے)، پھر کوئ کی ری چیک کرتا ہے، صرف واقعی کام نہ ملنے پر سیسپینڈ کی اجازت دیتا ہے؛ سیسپینڈ واپسی پر `finish_sleep` کال کرتا ہے۔ `WakeMatrix<R>` ہر کور کے لیے ایک الگ کیش لائن ایلائنڈ گیٹ محفوظ رکھتا ہے، `new` سے آزادانہ اسٹیٹ بنایا جا سکتا ہے، یا `new_with_state` سے ایکسیکیوٹر کا `CoreState` شیئر کیا جا سکتا ہے۔
- ریموٹ طور پر `!Send` فیوچرز کا اجرا: `SpawnClient::spawn_on` کی شرائط `F: AsyncFnOnce() -> T + Send + 'static` اور `T: Send + 'static` ہیں؛ کلوژر کا ماحول اور آؤٹ پٹ دونوں کو تھریڈز کے درمیان منتقل ہونا پڑتا ہے، جبکہ ہدفی کور پر تیار کردہ فیوچر `!Send` ہو سکتا ہے اور `Rc`، `Cell` یا `RefCell` رکھ سکتا ہے۔ ہدفی کور تھریڈ کے `CoreContext` میں داخل ہونے کے بعد کلوژر کو اجرا کرتا ہے اور `try_spawn_local` کے ذریعے فیوچر کو شیڈول کرتا ہے؛ پینک کو پکڑ کر `MeshError::TaskPanicked` میں تبدیل کر دیا جاتا ہے۔ نتیجہ `RemoteJoinHandle<T>` کے ذریعے واپس کیا جاتا ہے، جو `hio_queue::Oneshot` پر مبنی لاک فری سنگل ویلیو چینل ہے۔ ہدفی کور نتیجہ جاری کرتے وقت لاک نہیں لگاتا، اس لیے انتظار اصل کور، کسی تیسرے کور یا بیرونی ایکزیکیوٹر پر کیا جا سکتا ہے؛ ہینڈل کو چھوڑنے سے صرف انتظار منسوخ ہوتا ہے، ٹاسک نہیں۔ ٹاسک پہلے قطار میں شامل ہوتا ہے اور پھر ویک اپ کیا جاتا ہے، اس لیے `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` واپس کرتا ہے: بیرونی جزو صرف یہ ظاہر کرتا ہے کہ ٹاسک قطار میں شامل نہیں ہوا، جبکہ اندرونی جزو قطار میں شامل ٹاسک کے ویک اپ کے نتیجے کو بتاتا ہے۔ ویک اپ ناکام ہونے پر `MeshError::WakeFailed` واپس کیا جاتا ہے؛ ٹاسک اب بھی ان باکس میں رہتا ہے اور ہینڈل مؤثر رہتا ہے۔ کال کرنے والا `SpawnClient::notify` کے ذریعے ویک اپ دوبارہ کوشش کر سکتا ہے اور پھر معمول کے مطابق ہینڈل کو await کر کے نتیجہ حاصل کر سکتا ہے؛ دوبارہ ارسال کرنے کی ضرورت نہیں اور نتیجہ بھی ضائع نہیں ہوتا۔
- متناسب شیپ شدہ کنٹینر: `Sharded<T>` ہر کور کے لیے مخصوص تھریڈ پر `!Send` سروس انسٹنس کی ایک کاپی تیار کرتا ہے۔ `invoke_on` / `invoke_on_all` / `map_reduce` کورز کے درمیان کالز کرتے اور نتائج یکجا کرتے ہیں، جبکہ `stop` پہلے ٹاسکس خالی کرتا ہے اور پھر ایک ایک کر کے ریسورسز واپس لیتا ہے۔ `invoke_on` صرف ایک بار ویک اپ بھیجتا ہے: ٹاسک جب اس شیپ کے `SpawnInbox` میں لکھتا ہے تو شیپ کا اپنا مرکزی ویکر ہدفی فیوچر کو نشان زد کرتے ساتھ لوپ کو بھی ویک اپ کرتا ہے؛ شیپ کا لوپ اور اسٹاپ سگنل ایک ہی اندرونی لاک فری ویک اپ سلاٹ `WakeSlot` استعمال کرتے ہیں۔ پرانے ویکر کو تبدیل کرتے وقت اسے صرف ریٹائرڈ لنکڈ لسٹ میں لگا دیا جاتا ہے، اور سلاٹ کے ڈسٹرکٹر کے بعد اسے آزاد کیا جاتا ہے۔ اسٹارٹ اپ انٹریز تین درجوں میں ہیں: `start_with` واحد پیرامیٹر کے ساتھ اسٹارٹ کرتا ہے، `start_with_arg` ہر کور کے لیے الگ پیرامیٹر لیتا ہے، اور `start_with_enter` ڈرائیور بننے کے بعد ایک ایسا انٹری گیٹ نصب کرتا ہے جو ورک تھریڈ کے ساتھ باقی رہتا اور اخراج تک فعال رہتا ہے؛ یہ `init` اور تمام کالز کو اوور رائٹ کرتا ہے۔ `start_with_enter_tick` شیپ شدہ ایکزیکیوٹر کو کال کرنے والے کے رن ٹائم ٹائمر اسکیل کو برقرار رکھنے دیتا ہے۔ `core_cnt`، `stop` اور `stop_blocking` بالترتیب شیپس کی تعداد، اور ایسینکرنس یا سنکرونس بندش معلوم کرتے ہیں۔
- سوکٹ تقسیم: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` کورز کی تعداد، رِنگ کی گنجائش، ویک اپ میٹرکس اور انتخابی حکمتِ عملی کو مقرر کرتا ہے۔ `split` ہر کور کو ایک `SockCorePort`، مشترکہ `Arc<CoreLoadTable>` اور `Arc<WakeMatrix<R>>` فراہم کرتا ہے۔ `CoreLoadTable` میں ہر کور کے لیے کیش لائن سے ہم سطح `AtomicU32` ہوتا ہے؛ `SelectPolicy::PowerOfTwo` صرف دو ریلکسڈ ریڈز کرتا ہے اور مستقل وقت میں ہدف منتخب کر لیتا ہے، `RoundRobin` پورٹ کے ذاتی کرسر کو استعمال کرتا ہے، اور `LeastLoaded` لکیری اسکین کرتا ہے۔ رینڈم سورس `fastrand::Rng` ہے اور اس کا سید کال کرنے والا فراہم کرتا ہے۔ ہر تقسیم کے دوران پہلے `OwnedConnGuard::acquire` ہدفی لوڈ سلاٹ قبضے میں لیتا ہے؛ رِنگ بھر جانے، عمل منسوخ ہونے یا بندش کی صورت میں لفافے کے ڈسٹرکٹر کے ساتھ یہ خودکار طور پر واپس ہو جاتا ہے۔ ہدفی کور `try_recv_from` یا `drain_inbox` کے ذریعے `AdoptedSock<S>` حاصل کرتا ہے؛ سوکٹ کے بقا کے دوران لوڈ شمار برقرار رہتا ہے، اور گیٹ ختم ہونے کے بعد متعلقہ کور کا شمار ایک کم ہو جاتا ہے۔ اگر کوئی دوسرا کنکشن نہ ہو تو یہ صفر ہو جاتا ہے۔ `dispatch_to` براہِ راست مقررہ کور پر ڈیلیور کرتا ہے، `try_recv_envelope_from` گیٹ کے ساتھ `SockEnvelope<S>` واپس لیتا ہے؛ `new_from_remote_li` ہر کور کے ویک اپ ہینڈل سے براہِ راست ڈسپیچر بناتا ہے، جبکہ `load_table` / `wake_gate` / `has_pending` ورک تھریڈز کو معلومات معلوم کرنے دیتے ہیں۔

## فائل لی آؤٹ

- `src/lib.rs`: ماڈول کے اعلان، کریٹ روٹ کی ری ایکسپورٹ، کریٹ لیول کی دستاویزی اور گلوبل لئنٹ پابندیاں۔
- `src/error.rs`: `MeshError` کی مختلف فیل برانچز اور `Result<T>` کا آل گیز۔
- `src/spsc.rs`: `MeshSpscMatrix` اور ہر کور کے اینڈ پوائنٹ `CoreEndpoint`۔
- `src/mpsc.rs`: `MpscInbox` اور پروڈیوسر ہینڈل `MpscPush`۔
- `src/wake.rs`: `CoreWakeGate` چار اسٹیٹ ایجز اور `WakeMatrix`۔
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker` اور `hio_queue::Oneshot` پر مبنی `RemoteJoinHandle`۔
- `src/sharded/`: `Sharded<T>` متناسب شیپ شدہ کنٹینر، جس میں ہر شیپ کا ان باکس، ویک اپ سلاٹ، اسٹارٹ اپ ہینڈ شیک، اسٹاپ سگنل اور ورک تھریڈ کا لائف سائیکل شامل ہے؛ ورک تھریڈ اسٹیک کی نچلی حد رن ٹائم کے مطابق رہتی ہے۔
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` اور `SelectPolicy`۔
- `examples/spawn_dispatch.rs`: دورانیہ `!Send` فیوچر کی ایکسیکوشن اور کور-بے-کور سوکٹ ڈسپاچ کی مکمل ڈیمو۔

## استعمال اور انٹرفیس

مندرجہ ذیل مکمل چلنے والا نمونہ `examples/spawn_dispatch.rs` سے مطابقت رکھتا ہے:

```rust
//! ورک کور پر `!Send` فیوچر چلائیں، اور میش کے کورز کے درمیان سوکیٹس تقسیم کریں۔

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

/// ریموٹ اسپاؤنڈڈ ورک کور کو وصول کریں۔
const SPAWN_CORE: usize = 0;

/// ڈسپچر کو دیے جانے والے سوکیٹس کی تعداد۔
const CONN_CNT: usize = 16;

/// ڈسپچر کے کورز کی تعداد۔
const CORE_CNT: usize = 3;

/// رنج کی صلاحیت: ہر تقسیم شدہ سوکیٹ ڈھل سکتا ہے، کوئ بھرنے پر رول بیک نہیں ہوگا۔
const RING_CAP: usize = CONN_CNT;

/// ہر راؤنڈ میں ورک تھریڈ کے سنبھالنے والے جابز اور ٹاسکس کا بجٹ۔
const BUDGET: usize = 32;

/// لینیئر سوکیٹ کی نمائندگی: غیر `Copy`، اس لیے تقسیم پر حقیقی ڈی اسکرپٹر کی طرح موومنٹ ہوتی ہے۔
struct MockUnboundSock {
  /// فائل ڈی اسکرپٹر کی جگہ انوکھا شناختی نمبر۔
  fd_id: usize,
}

/// سوکیٹ شناخت سے ماخوذ حتمی کونٹر پارٹی ایڈریس۔
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ان باؤنڈ چینل پر مبنی واکنگ ہینڈل۔
///
/// سلپ ری چیک اور سیسپینڈ کے درمیان بھیجی گئی واکنگ کوئ میں رہ جاتی ہے، اس لیے
/// ورک تھریڈ پہلے سے ہونے والی نوٹیفیکیشن پر بلاک نہیں ہوگا۔
#[derive(Clone)]
struct ParkWake {
  /// سیسپینڈڈ ورک تھریڈ کو جگائیں۔
  tx: Sender<()>,
}

impl ParkWake {
  /// ورک تھریڈ کے ری سیور اینڈ اور متعلقہ ہینڈل بنائیں۔
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// کبھی سیسپینڈ نہ کرنے والے کور کے لیے ہینڈل بنائیں۔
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

/// انتظار کرنے والے تھریڈ کی سیسپینڈ ختم کرنے والا لوکل ٹاسک ویکر۔
struct ThreadWake {
  /// `block_on` میں بلاکڈ تھریڈ۔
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

/// کالر تھریڈ پر `fut` کو مکمل ہونے تک چلائیں۔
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

/// ایک کور کے لیے اسپاؤنڈڈ جابز اور لوکل ٹاسکس ختم کریں، یہاں تک کہ `stop` سیٹ ہو۔
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` پہلے قطار میں لگے جابز چلاتا ہے، پھر سلپ گیٹ کے فول بیریئر کے تحت
    // ان باکس اور لوکل کوئ کی ری چیک کرتا ہے، اور پھر سیسپینڈ کی اجازت دیتا ہے۔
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

/// `SPAWN_CORE` پر `!Send` فیوچر چلائیں اور نتیجے کا انتظار کریں۔
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // اندرونی جزو قطار میں شامل ٹاسک کے ویک اپ کے نتیجے کو ظاہر کرتا ہے؛ اگر ویک اپ دوبارہ کوشش کرنے کی ضرورت بھی ہو، ہینڈل پھر بھی مؤثر رہتا ہے۔
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // دو `Rc<Cell>` لوکل وییریبلز اس فیوچر کو `!Send` بناتے ہیں؛ دونوں صرف
      // ورک کور پر بنائے اور استعمال کیے جاتے ہیں، کبھی کالر تھریڈ پر نہیں۔
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // سیسپینڈڈ ورک تھریڈ کو آزاد کریں، تاکہ اس کا لوپ اسٹاپ فلگ دیکھ سکے۔
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// پاور آف ٹو ری اینڈم سیلکشن سے سوکیٹس تقسیم کریں اور لوڈ ریلیف چیک کریں۔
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

  // کور 0 ایکسپٹیئر کے طور پر کام کرتا ہے: ہر سوکیٹ پاور آف ٹو
  // پالیسی سے چنتا جاتا ہے، اور ٹارگیٹ کور کے ڈائریکٹڈ رنج سے گزرتا ہے۔
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ہر پورٹ اپنی کور کے لیے بھیجے گئے سوکیٹس ختم کرتا ہے۔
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

  // قبول شدہ سوکیٹس چھوڑنا تمام گارڈس کو آزاد کرتا ہے، اور لوڈ ٹیبل کو صفر کرتا ہے۔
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

## ڈیزائن کا پس منظر

کراس کور کومونیکیشن کے دو عام طریقے ہیں: ایک گلوبل کوئ شیئر کرنا، یا ہر کور جوڑے کے لیے الگ چینل بنانا۔ شیئرڈ کوئ کو گلوبل سنجوگیں درکار ہوتی ہے، کورز جتنا زیادہ ہوں گے مقابلہ اتنا شدید ہوگا؛ الگ چینلز مقابلہ کو ایک کور جوڑے تک محدود کرتے ہیں، لیکن `core_cnt²` رنجز کے سلاٹ میموری حقیقی ٹریفک سے کہیں زیادہ ہو سکتا ہے۔ `hio_mesh` الگ چینلز کے لوک فری اوصاف برقرار رکھتا ہے، ساتھ ہی سلاٹ ایلوکیشن کو پہلی لکھائی تک موخر کرتا ہے: فکسڈ لاگت صرف `core_cnt²` رنج ہیڈز اور `core_cnt` واکنگ گیٹس ہیں، حقیقی لاگت سرگرم ڈائریکٹڈ جوڑوں کے ساتھ بڑھتی ہے۔ غیر فعال کور جوڑے نہ سلاٹس ایلوکیٹ کرتے ہیں، نہ کیش لائن مقابلہ پیدا کرتے ہیں۔

سلپ ایج ڈیزائن دونوں اطراف کی لاگت کی عدم توازن کے لیے ہے۔ پروڈیوسر ہر پیغام پر صرف ایک `light_barrier` اور ایک اسٹیٹ ریڈ چلاتا ہے، `CORE_RUNNING` یا `CORE_NOTIFIED` ٹارگیٹ پر سسٹم کال نہیں ہوتی؛ کنزیومر ہر سیسپینڈ پر صرف ایک `heavy_barrier` چلاتا ہے، اور سلپ اسٹیٹ میں داخل ہونے کے بعد کوئ ری چیک سے لوست واکنگ ونڈو بند کر لیتا ہے۔ صرف `CORE_SLEEPING` سے `CORE_PENDING` تک کلیم کرنے والا پروڈیوسر بیک اینڈ واکنگ کال کرتا ہے، بیک اینڈ قبول کرنے کے بعد `CORE_NOTIFIED` پبلش ہوتی ہے؛ ناکامی پر `CORE_SLEEPING` پر واپس، بعد کے پروڈیوسرز کی نوٹیفیکیشن سے واکنگ دوبارہ شروع ہوگی۔ `CORE_PENDING` پر ٹکرائے پروڈیوسر اس کلیم کے حتمی ہونے کا انتظار کرتے ہیں، اس لیے «کلیم ہو چکی لیکن کبھی نہیں پہنچی» کو نوٹیفائیڈ سمجھنے والا ایج نہیں ہوتا۔ گیٹ کور وار الگ کیش لائن پر پیلڈ ہوتا ہے، ایک پروڈیوسر کی نوٹیفیکیشن آس پاس کے کور کے سلپ اسٹیٹ کو انولیڈیٹ نہیں کرتی۔

سوکٹ پلسمینٹ دوسرے درجے کی بے ترتیب سیلکشن استعمال کرتا ہے: ہر بار صرف دو کورز کے ریلاکسڈ کاؤنٹس پڑھے جاتے ہیں اور ہلکا والا چنتا جاتا ہے، نہ گلوبل لاک کی ضرورت ہے اور نہ تمام کورز کا ایٹومک اسناپ شاٹ۔ `CoreLoadTable` کے کاؤنٹرز الگ الگ ہیں، سیلکشن کا نتیجہ صرف پلسمینٹ کی ہدایت ہے سنکرائنزمز پوائنٹ نہیں؛ حقیقی درستگی `OwnedConnGuard` یقینی بناتا ہے، رینگ پوری، کینسلیشن اور کلوز envolop کی اےکرےشن پر درست طریقے سے ایک مختص رول بیک کرتے ہیں۔ سیلیکٹر کی حالت پورٹ کے ساتھ اسی کور پر رہتی ہے، `PowerOfTwo` اور `RoundRobin` مستقل وقت میں ہیں، `LeastLoaded` لینیئر اسکین ہے۔
