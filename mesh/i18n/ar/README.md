# hio_mesh

طبقة الاتصال بين الأنوية في وقت تشغيل hio، مصمَّمة لتعدد الأنوية مع مشاركة الذاكرة وأوقات التشغيل المرتبطة بالخيط. تحافظ على قناة موجهة بمُنتِج واحد مُستهلك واحد لكل زوج من الأنوية، وصندوق وارد لكل نواة يمكن للمُنتِجين الخارجيين الكتابة فيه بالتوازي، وتنسّق الاستيقاظ بين الأنوية عبر حوافّ السبات.

فوق قنوات النقل وصناديق الوارد، توفَّر ثلاثة أنظمة فرعية: يقوم `SockDispatcher` بتوزيع المقابس غير المرتبطة المستلمة من جانب الاستماع على الأنوية المختلفة بحسب الحمل؛ وينشئ `SpawnHub` صناديق وارد لكل نواة ثم يقسمها إلى عاملٍ (`worker`) وعميلٍ (`client`)، بينما تُسدي `SpawnClient::spawn_on` مهامّ من نوع `!Send` future إلى النواة المحددة للتنفيذ؛ ويحتفظ `Sharded<T>` بنسخة من خدمة من نوع `!Send` على خيط مخصص لكل نواة، مع توفير نقاط استدعاء عبر الأنوية. يستخدم `Sharded` مباشرةً `SpawnInbox` وخانة الإيقاظ `WakeSlot` الداخليّين لكل شريحة، دون المرور عبر `SpawnHub` أو `WakeMatrix`. لا تنقل هذه المسارات سوى الملكية، ولا تشارك حالة المهام.

## الميزات الأساسية

- مصفوفة SPSC أحادية الاتجاه ذات إسناد مؤجَّل: `MeshSpscMatrix::new(core_cnt, ring_cap)` يسند فقط `core_cnt²` رأسًا من نوع `CachePad<LazySpscRing<T>>`، ولا تُسند مصفوفات الخانات إلا عند أول كتابة. الأزواج الموجَّهة غير المتصلة والأقطار غير المستخدمة لا تشغل ذاكرة خانات. `CachePad` محاذاة على 128 بايت على x86_64 وaarch64، فلا تتنافس الأزواج الموجَّهة المتجاورة على أسطر الكاش. المصفوفة من نوع `!Sync`، ويقطّع `split` لكل نواة نقطة نهاية `CoreEndpoint` فريدة؛ النقطة النهائية `Send` لكنها `!Sync`، مما يضمن أن لكل حلقة خيطَ منتج واحد فقط وخيطَ مستهلك واحد فقط.
- صندوق وارد MPSC مُجزَّأ دون تغليف: يخزّن `MpscInbox<T>` القيم مباشرةً عبر `hio_queue::MpscSeg<T>`، ولا يُخصَّص أيُّ ذاكرة قبل أول عملية إدخال. وعند استقرار التدفق، يُعاد استخدام كتل من 64 خانة مع الاحتفاظ بكتلتين احتياطيتين، فلا يُغلَّف كلُّ رسالة. عند الإدخال: يُنفَّذ أولًا `pending_cnt.fetch_add(1, Release)` ثم تُكتب القيمة، فلا تفوت إعادةُ الفحص عند حافة السكون أيَّ عنصر قيد النشر؛ أما `try_pop` فينفّذ `fetch_sub(1, Release)` بعد الاستخراج، وعند مواجهة عنصر محجوز لم يُنشر بعد يتراجع بدلًا من الدوران الفارغ، ويمكن لـ `trim_spare` إعادة الكتل الاحتياطية. تنفّذ مقابض المنتج `MpscPush<'_, T>` و`InboxTx<T>` سمة `Sync` لدعم كتابة مشتركة من عدة منتجين، بينما توفّر `InboxRx<T>` و`MpscInbox` دالّتي `recv_async` و`drain_async` دون أيّ استطلاع، عبر خانة إيقاظ أحادية البايت وغير مقفلة تُدعى `InboxWaker`.
- حافة سبات للاستيقاظ: `CoreWakeGate<R>` تنسّق الجانبَين بأربع حالات: `CORE_RUNNING` و`CORE_SLEEPING` و`CORE_PENDING` و`CORE_NOTIFIED`، وآلة الحالات تعيد استخدام `hio_queue::SleepGate`، وتُغلق نفس حافة ديكر مع المنفِّذ ومكوّنات hio الأخرى. المُنتِج ينشر الرسالة أولاً، ينفّذ `light_barrier` ثم يقرأ الحالة؛ فقط الحافة الضيّقة من `CORE_SLEEPING -> CORE_PENDING` تستدعي `RemoteWake` داخل النواة، ولا تُضبط `CORE_NOTIFIED` إلّا بعد قبول الخلفية. المُنتِج الذي يصطدم بـ`CORE_PENDING` ينتظر استقرار هذه المطالبة، ولن يُعامل مطالبة لم تُسلَّم على أنها مُبلَّغ؛ فشل الاستيقاظ يُرجع الحافة إلى `CORE_SLEEPING`، والمُنتِج التالي (أو إعادة المحاولة من المستدعي) يُعيد تهيئة الاستيقاظ. المُستهلك في `prepare_sleep` يدخل حالة السبات أولاً (هذه العملية تشمل تفريغ عازل الكتابة على مستوى العملية كاملاً)، ثم يعيد فحص الطابور، ولا يُسمح بالتعليق إلّا إذا لم يكن هناك عمل فعلاً؛ بعد عودة التعليق يُستدعى `finish_sleep`. `WakeMatrix<R>` يحافظ على بوابة محاذاة سطر كاش مستقلة لكل نواة، يمكن بناؤها بشكل مستقل عبر `new` أو مشاركة `CoreState` المنفِّذ عبر `new_with_state`.
- تنفيذ `!Send` future عن بُعد: تقتصر قيود `SpawnClient::spawn_on` على `F: AsyncFnOnce() -> T + Send + 'static` و`T: Send + 'static`، إذ يجب أن تعبر بيئة الإغلاق ومخرجاته بين الخيوط. ويمكن للمهمة المستقبلية التي يبنيها الإغلاق داخل النواة المستهدفة أن تكون من نوع `!Send` وأن تحتفظ بـ `Rc` أو `Cell` أو `RefCell`. تنفّذ النواة المستهدفة الإغلاق بعد دخول الخيط إلى `CoreContext`، ثم تُجدول المهمة المستقبلية عبر `try_spawn_local`؛ يُلتقط أيّ panic ويُحوَّل إلى `MeshError::TaskPanicked`. تُرجَع النتيجة عبر `RemoteJoinHandle<T>`، وهو مقبض مبنيٌّ على قناة أحادية القيمة غير مقفلة من نوع `hio_queue::Oneshot`؛ عند نشر النواة المستهدفة للنتيجة لا تُستخدَم أيُّ قفل، ويمكن الانتظار من النواة الأصلية أو نواة ثالثة أو منفِّذ خارجي. لا يؤدّي التخلّص من المقبض إلّا إلى إلغاء الانتظار، دون إلغاء المهمة. تُضاف المهمة إلى الطابور أولًا ثم تُوقَظ، ولذلك تُرجع `spawn_on` القيمة `(RemoteJoinHandle<T>, Result<()>)`: تعبّر الطبقة الخارجية فقط عن عدم الإضافة إلى الطابور، بينما تُبلِغ الطبقة الداخلية عن نتيجة إيقاظ المهمة المُضافة. عند فشل الإيقاظ تُرجع `MeshError::WakeFailed`، فتبقى المهمة في صندوق الوارد والمقبض صالحًا، ويستعيد المستدعي الإيقاظ عبر `SpawnClient::notify` ثم ينتظر المقبض كالمعتاد (`await`) للحصول على النتيجة، دون إعادة إرسال ودون خسارة للنتيجة.
- حاوية متماثلة مجزأة: تبني `Sharded<T>` نسخةً من خدمة من نوع `!Send` على خيط مخصّص لكل نواة، وتوفر `invoke_on` / `invoke_on_all` / `map_reduce` استدعاءات عبر الأنوية وتجميع النتائج، بينما تُفرِّغ `stop` المهام أولًا ثم تستعيد الموارد واحدًا تلو الآخر. ترسل `invoke_on` إشارة إيقاظ واحدة فقط: بعد كتابة المهمة في `SpawnInbox` الخاص بالشريحة، يُميِّز موقظ الشريحة الجذريّ (root waker) المهمة المستقبلية المستهدفة ويُوقظ الحلقة معًا. وتتشارك حلقة الشريحة وإشارة التوقف في خانة إيقاظ داخلية واحدة غير مقفلة تُدعى `WakeSlot`؛ عند استبدال الموقظ القديم يُعلَّق الصندوق القديم فقط في قائمة إحالة (retired list) ولا تُحرَّر ذاكرته إلّا عند تدمير الخانة. توجد ثلاث مستويات لنقاط بدء التشغيل: تبدأ `start_with` بمعامل وحدة، وتقبل `start_with_arg` معاملًا لكل نواة، بينما تثبّت `start_with_enter` حارسَ دخولٍ يعيش مع خيط العمل حتى الخروج بعد إنشاء الدافع (driver)، مغطِّيًا `init` وجميع الاستدعاءات؛ أمّا `start_with_enter_tick` فيدعِ منفّذ الشريحة أن يتّبع مقياس المؤقّت الخاصّ ببيئة تشغيل المستدِع. وتستفسر `core_cnt` و`stop` و`stop_blocking` على التوالي عن عدد الشرائح وعن الإغلاق غير المتزامن أو المتزامن.
- توزيع المقابس: تُثبّت `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` عددَ الأنوية وسعة الحلقة ومصفوفة الإيقاظ وسياسة الاختيار، بينما تُرجع `split` منفذَ `SockCorePort` لكل نواة مع جدول تحميل مشترك من نوع `Arc<CoreLoadTable>` ومصفوفة إيقاظ مشتركة من نوع `Arc<WakeMatrix<R>>`. يحتوي `CoreLoadTable` على قيمة `AtomicU32` محاذية لسطر ذاكرة التخزين المؤقت لكل نواة. تنفّذ `SelectPolicy::PowerOfTwo` عمليتي قراءة غير متزامنتين (relaxed) فقط وتختار الهدف في زمن ثابت، بينما تستخدم `RoundRobin` مؤشّرًا خاصًا بكل منفذ، وتُجري `LeastLoaded` مسحًا خطيًا. يكون مصدر العشوائية `fastrand::Rng` مع بذرة يحددها المستدعي. في كل عملية توزيع، يحتجز `OwnedConnGuard::acquire` خانة الحمل المستهدفة أولًا، وعند امتلاء الحلقة أو الإلغاء أو الإغلاق يُعاد التراجع تلقائيًا عند تدمير الغلاف. تحصل النواة المستهدفة على `AdoptedSock<S>` عبر `try_recv_from` أو `drain_inbox`، ويظل عداد الحمل ثابتًا طوال حياة المقبس؛ عند تحرير الحارس يُخفَّض عداد تلك النواة بمقدار واحد، ويعود إلى الصفر إذا لم تكن هناك اتصالات أخرى. تُرسل `dispatch_to` مباشرةً إلى النواة المحددة، بينما تستعيد `try_recv_envelope_from` غلافًا من نوع `SockEnvelope<S>` مع حارسه. وتُنشئ `new_from_remote_li` موزّعًا مباشرةً بمقابض الإيقاظ الخاصة بكل نواة، وتتيح `load_table` / `wake_gate` / `has_pending` لخيط العمل الاستعلام.

## توزيع الملفات

- `src/lib.rs`: إعلانات الوحدات، إعادة تصدير جذر الحزمة، توثيق مستوى الحزمة، وقواعد lint العامة.
- `src/error.rs`: أغصان الفشل المختلفة لـ`MeshError` واسم البديل لـ`Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` ونقطة النهاية `CoreEndpoint` لكل نواة.
- `src/mpsc.rs`: `MpscInbox` ومقبض المنتج `MpscPush`.
- `src/wake.rs`: حافة `CoreWakeGate` بأربع حالات و`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub` و`SpawnClient` و`SpawnWorker` و`RemoteJoinHandle` المبني على `hio_queue::Oneshot`.
- `src/sharded/`: حاوية `Sharded<T>` متماثلة مجزأة، تتضمن صندوق وارد لكل شريحة، وخانة إيقاظ، ومفاوضة بدء تشغيل، وإشارة إيقاف، ودورة حياة خيوط العمل؛ ويتطابق الحدُّ الأدنى لمكدس خيط العمل مع قيمة وقت التشغيل.
- `src/dispatch.rs`: `SockDispatcher` و`SockCorePort` و`SockDispatchSplit` و`SockEnvelope` و`AdoptedSock` و`CoreLoadTable` و`OwnedConnGuard` و`CoreSelector` و`SelectPolicy`.
- `examples/spawn_dispatch.rs`: عرض كامل للتنفيذ البعيد لمستقبل `!Send` وتوزيع المقابس حسب النواة.

## الاستخدام والواجهة

المثال القابل للتنفيذ الكامل أدناه يتوافق مع `examples/spawn_dispatch.rs`:

```rust
//! ! تشغيل مُستقبَل `!Send` على نواة عمل، وتوزيع المقابس بين أنوية mesh.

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

/// استقبال نواة عمل مُنجَدة عن بُعد.
const SPAWN_CORE: usize = 0;

/// عدد المقابس المُسلَّمة إلى المُوَزِّع.
const CONN_CNT: usize = 16;

/// عدد الأنوية التي يغطيها المُوَزِّع.
const CORE_CNT: usize = 3;

/// سعة الحلقة: كل مقيس موزَّع يتسع، ولا رجوع بسبب امتلاء الطابور.
const RING_CAP: usize = CONN_CNT;

/// ميزانية المهام والوظائف المعالَجة لكل جولة خيط عمل.
const BUDGET: usize = 32;

/// مقيس خطّي مُحاكى: غير `Copy`، لذا يُنقل أثناء التوزيع كوصف حقيقي.
struct MockUnboundSock {
  /// معرِّف فريد مكان وصفيّ الملف.
  fd_id: usize,
}

/// عنوان نظير حتمي مشتق من معرِّف المقبس.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// مسندة استيقاظ مدعومة بقناة غير محدودة.
///
/// الاستيقاظات الصادرة بين إعادة فحص السبات والتعليق تبقى في الطابور، لذا
/// خيط العمل لن يسدّ على إشعار حدث بالفعل.
#[derive(Clone)]
struct ParkWake {
  /// إيقاظ خيط عمل معلّق.
  tx: Sender<()>,
}

impl ParkWake {
  /// إنشاء الطرف المستقبِل الذي يملكه خيط العمل والمسندة المقابلة.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// إنشاء مسندة لنواة لا تعلَّق أبداً.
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

/// مُوقِّt مهمة محلية يحرّر خيطاً منتظراً من التعليق.
struct ThreadWake {
  /// خيط مسدود في `block_on`.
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

/// دفع `fut` حتى الاكتمال على الخيط المستدعي.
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

/// تفريغ المهام المُنجَدة والمهام المحلية لنواة واحدة حتى ضبط `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` يشغّل الوظائف في الطابور أولاً، ثم تحت الحاجز الكامل لبوابة السبات
    // يعيد فحص الصندوق الواردي والطابور المحلي، ثم يسمح بالتعليق.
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

/// تشغيل مُستقبَل `!Send` على `SPAWN_CORE` والانتظار للنتيجة.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // الطبقة الداخلية تُبلِّغ عن نتيجة إيقاظ المهمة المُضافة إلى الطابور؛ وحتى لو دعت الحاجة إلى إعادة محاولة الإيقاظ، يبقى المقبض صالحًا.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // متغيَّران محليَّان `Rc<Cell>` يجعلان هذا المُستقبَل `!Send`؛ كلاهما
      // يُخلق ويُستخدم فقط على نواة العمل، لا على الخيط المستدعي أبداً.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // تحرير خيط العمل المعلَّق، لتلاحظ حلقة التوقف.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// توزيع مقابس محاكاة باختيار عشوائي تربيعي، والتحقق من تحرير الحمل.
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

  // النواة 0 تعمل كمَنح: كل مقيس
  // يُختار بسياسة عشوائية تربيعية، ويُمرَّر عبر حلقة النواة الهدف الموجهة.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // كل ميناء يفرّغ المقابس المرسلة إلى نواته.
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

  // إسقاط المقابس المُتَبَنّية يحرّر جميع الحُرَّاس ويصفِّر جدول الحمل.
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

## الخلفية التصميمية

للاتصال بين الأنوية طريقتان شائعتان: مشاركة طابور شامل، أو إنشاء قناة مستقلة لكل زوج من الأنوية. الطابور الشامل يحتاج مزامنة شاملة، وكلما زادت الأنوية اشتدّ التنازع؛ القنوات المستقلة تحصر التنازع بين زوج من الأنوية، لكن ذاخانه خانات `core_cnt²` حلقة قد تتجاوز حجم الاتصال الفعلي بكثير. `hio_mesh` يحتفظ بخاصية عدم القفل للقنوات المستقلة مع تأجيل تخصيص الخانات إلى أول كتابة: التكلفة الثابتة هي فقط `core_cnt²` رأس حلقة و`core_cnt` بوابة استيقاظ، والتكلفة الفعلية تنمو مع الأزواج الموجهة النشطة. أزواج الأنوية الخاملة لا تخصّص خانات ولا تُحدِث تنازع سطور كاش.

تصميم حافة السبات يستهدف عدم تماثل التكلفة بين الجانبَين. المُنتِج على كل رسالة ينفّذ `light_barrier` واحد وقراءة حالة واحدة، الهدف في `CORE_RUNNING` أو `CORE_NOTIFIED` لا يستدعي نداءً نظامياً؛ المُستهلك عند كل تعليق ينفّذ `heavy_barrier` واحد فقط، وإعادة فحص الطابور بعد الدخول في حالة السبات تُغلق نافذة فقدان الاستيقاظ. فقط المُنتِج الذي يطالب من `CORE_SLEEPING` إلى `CORE_PENDING` يستدعي استيقاظ الخلفية، ولا تُنشر `CORE_NOTIFIED` إلّا بعد قبول الخلفية؛ الفشل يُرجع إلى `CORE_SLEEPING` وإشعارات المُنتِجين اللاحقين تُعيد تهيئة هذا الاستيقاظ. المُنتِج الذي يصطدم بمطالبة `CORE_PENDING` قيد التنفيذ ينتظر استقرارها قبل الحسم، فلا تُعامل حافة «مطالبة لم تُسلَّم أبداً» على أنها مُبلَّغ. البوابات معزولة بسطر كاش مستقل لكل نواة، إشعار مُنتِج واحد لا يُبطل حالة سبات النواة المجاورة.

يستخدم وضع المقبس اختيارًا عشوائيًا من مرتين: في كل مرة يُقرأ عداد مرن لنوعين من النوى ويُختار الأخف، دون حاجة لقفل عام أو لقطة ذرّية لجميع النوى. عدادات `CoreLoadTable` مستقلة بذاتها، والنتيجة ليست سوى تلميح للوضع وليس نقطة تزامن؛ الضمان الحقيقي للصحة يأتي من `OwnedConnGuard`، الذي يُرجع التخصيص مرة واحدة بدقة عند تدمير الغلاف في حالات امتلاء الحلقة أو الإلغاء أو الإغلاق. حالة المُختار تبقى مع الميناء في النواة المحلية، `PowerOfTwo` و`RoundRobin` في وقت ثابت، و`LeastLoaded` مسح خطي.
