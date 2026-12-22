# hio_chan

مكتبة قنوات hio: نواة طابور خالية من القفل موحّدة توفر نقاط النهاية الحاصرة وغير المتزامنة في آنٍ واحد.

يُحدَّد النوع الثابت عند إنشاء القناة، ويمكن عكس اتجاه النقاط النهاية بدون أي نسخ. تُثبَّت عقد الانتظار (للإيقاف والاستيقاظ) على مستقبَل أو على إطار الذاكرة الخاص بالمُستدعي، ولا يخصص الإرسال والاستقبال العاديان ذاكرة المكدّس.

## تقييم الأداء

${ ./bench.md }

## الميزات الأساسية

- عقد انتظار مثبّتة على الذاكرة: `SingleWait` مضمّنة داخل نواة القناة، و`WaitNode` حقل مباشر في `RecvFut` و`SendFut`؛ الإيقاف غير المتزامن والإيقاف الحاصر يتشاركان آلة حالة واحدة، ومسار الانتظار لا يُغَلَّف (box).
- أنواع ثابتة: `spsc` و`mpsc` و`mpmc` تُختار في وقت الترميز: تنفيذ الطابور، عدد المنتجين والمستهلكين، وسِجِل الانتظار؛ `Single` و`Multi` يحددان ما إذا كان بإمكان المقبض أن يُنسخ ويُشارَك عبر الخيوط.
- تفاعل النقاط النهاية الحاصرة وغير المتزامنة: أربع تركيبات بنائية تغطي الإرسال والاستقبال الحاصر، وغير المتزامن، والمختلط؛ `into_async` و`into_blocking` تنقل ملكية النواة مباشرةً دون نسخ البيانات.
- قناة استخدام مرّة واحدة بقراءة/كتابة ذرّية مفردة: `oneshot` يحدّد ملكية النواة عبر أعلام الخروج الخاصة بالمرسِل والمستقبِل على حدة؛ الجولة المكتملة لا تتضمن أي عملية ذرّية عند المستقبِل؛ `OneshotPool` يعيد استخدام النواة لتجنّب التخصيصات المكرّرة.
- بثّ الإغلاق: `NullQueue` لا يحمل رسائل، بل يبثّ فقط أن جميع المرسِلين أُغلِقوا؛ `CloseHandle` قابل للنسخ، وعند تحرير آخر مقبض أو استدعاء `close` صريحًا يُوقَظ المستقبِل.
- مجموعة انتظار مدمجة: `WaitGroup` يجمع خانة الانتظار، عدد الحُرّاس، وعدّاد المُلّاك في كلمة ذرّية 64-بتّ واحدة؛ `guard` وفَكّ حارس ينفّذان تحديثًا ذرّيًا واحدًا لكلٍّ منهما؛ `InlineWaitGroup` يمكن تضمينه مباشرةً في بنية.
- أصليّات التوجيه: يستخدم `Select` خريطة بتّ لتسجيل أحداث وصول حتى 64 قناة، وعند تجاوز الحدّ تُربط كلمات الفاضلة حسب الحاجة، ويدعم الانتظار المحجوز وغير المحجوز؛ عند تطابق نوع الفتحات النشطة تكتمل جولة المسح الكاملة داخل دالة أحادية الحالة. يثبّت `TypedSelect` نوع المستلِم في التوقيع، وعند التشغيل يسلك نفس مسار التوجيه الدوري لـ `Select` مستخدماً معامِل النوع فقط لرفض المستلمين من أنواع مختلفة في مرحلة الترجمة؛ يُفرّغ `Multiplex` القنوات المتماثلة البنية حسب وزن كل قناة.
- قناة ذاتية الخيط: `*_local_async` يعيد نقاط نهاية `!Send`، ويضمن المُترجم بقاء الطرفين في نفس الخيط، فتُغلق النواة جميع أسوار الاستيقاظ بين النوى.
- اختيار بروتوكول الإيقاظ حسب المنصة والسعة: عند إنشاء نقاط النهاية عبر الخيوط، يُحدَّد البروتوكول بناءً على `barrier::light_barrier_free()` والسعة؛ يسجّل Linux تسريع `membarrier`، بينما تتّخذ السعات الكبيرة ونقاط النهاية غير المحدودة على Windows بروتوكولاً غير متماثل («مسار ساخن بلا حواجز عتادية + تحديث واحد على مستوى العملية في جانب التوقف»)؛ أما السعات الصغيرة (`cap <= ASYNC_SC_MAX_BOUND`، 256) وبقية المنصّات فتبقى على SC المتماثل، انظر `shared::async_sc_bounded`.
- تكامل وقت التشغيل الاختياري: عند تفعيل `rt`، يُستيقظ النوى ذاتية الخيط عبر تسلسل LIFO ذرّي صفر، تُعاد دورة المؤقّت 4KB للتجاوز، وتُستردّ الكتل الخاملة من الطابور المقسّم عبر خطّاف بتردد 1Hz.

## بوابات الميزات

- البناء الافتراضي (بدون ميزات): قنوات، نقاط نهاية حاصرة وغير متزامنة، مسارات توجيه، مجموعات انتظار، قنوات استخدام واحد، وبثّ إغلاق
- `rt` (غير افتراضي): يُدخل [hio_exec](https://docs.rs/hio_exec)؛ ويضيف لنقاط النهاية غير المتزامنة `send_timeout` و`recv_timeout`، بالإضافة إلى `select_timeout_async` و`recv_timeout_async` و`bind_ui_wake` و`register_reclaim` و`TrimSpare` وبوابة إيقاظ واجهة المستخدم
- `spin-stats` (غير افتراضي): عدادات محليّة للخيوط لمُحدِّد الاختيار (`spin_stat::Stats` و`take` و`record_*`) مع تمرير `hio_queue/spin-stats`؛ يسجّل المُوجِّه عدد محاولات استكشاف الخانات لكل خيط؛ وعند الإيقاف الافتراضي تكون تكلفة العدّ صفراً

الوحدة `rt` ذاتها من نوع `pub(crate)`، غير معرَّضة خارجيًا؛ عند تفعيلها لا تُصدَّر إلا عبر جذر crate: `TrimSpare`، أما بوابة استيقاظ واجهة المستخدم فتُصدَّر عبر وحدة `ui_wake` و`ChanUiGate`.

نقاط النهاية غير المتزامنة لا تعتمد على `rt`: `send` و`recv` يولّدان مستقبِلات (futures) غير مُغلَّفة، و`send_with_timer` و`recv_with_timer` يقبلان أي مستقبَل مؤقّت.

## تخطيط الملفات

- `src/lib.rs`: إعلان الوحدات، وإعادة تصدير أنواع النقاط النهاية والأخطاء، بالإضافة إلى traits الموحّدة `BlockTx` و`BlockRx` و`AsyncTxOp` و`AsyncRxOp`.
- `src/error.rs`: أنواع أخطاء عمليات القناة والتجاوز.
- `src/block_tx.rs`: طرف الإرسال الحاصر `Tx` و`MTx` و`WeakTx`.
- `src/block_rx.rs`: طرف الاستقبال الحاصر `Rx` و`MRx` و`WeakRx` وعرض المُتكرّر.
- `src/async_tx.rs`: طرف الإرسال غير المتزامن `AsyncTx` و`MAsyncTx` ومستقبَل الإرسال غير المُغلف `SendFut`.
- `src/async_rx.rs`: طرف الاستقبال غير المتزامن `AsyncRx` و`MAsyncRx` ومستقبَل الاستقبال غير المُغلف `RecvFut`.
- `src/local.rs`: نقاط نهاية ذاتية الخيط `LocalTx` و`LocalRx` ومستقبِلات `!Send` `LocalSendFut` و`LocalRecvFut`.
- `src/spsc.rs`: مُنشِئ منتج/مستهلك مفرد، بالإضافة إلى ألقاب الأنواع `Ring` و`One` و`Seg`.
- `src/mpsc.rs`: منشئ متعدد المُنتِجين ووحيد المستهلك، بالإضافة إلى أسماء مستعارة للأنواع `Ring` و`One` و`Seg` و`SegFifo` و`Null`.
- `src/mpmc.rs`: منشئ متعدد المُنتِجين ومتعدد المستهلكين، بالإضافة إلى أسماء مستعارة للأنواع `Ring` و`One` و`Seg` و`SegFifo` و`Null`.
- `src/flavor.rs`: تعريفات الأنواع الثابتة `Flavor` و`FlavorMp` و`FlavorMc` و`FlavorSelect` و`Single` و`Multi`.
- `src/shared.rs`: نواة `ChanShared`، معزولة على سطر كاش 128 بايت بين الطابور وعدّاد الرجوع البارد.
- `src/wait/`: سجلّ الانتظار `WaitReg`، عقدة الحجب `BlockNode`، العقدة غير المتزامنة القابلة للتثبيت في المستقبل `WaitNode`، و`SingleWait` المضمَّنة.
- `src/wait_multi.rs`: سِجِل انتظار متعدّد المنتظرين `MultiWait`.
- `src/select/`: `Select`، `SelectMode`، `SelectToken` و`SelectRx`، وتشمل مدخلات غير متزامنة وتنفيذ الفتحات.
- `src/typed.rs`: غلاف نوعي متطابق لـ `Select` وهو `TypedSelect` و `TypedToken`، يثبّت المستلِم في مرحلة الترجمة عبر معامِل النوع.
- `src/sel_state.rs`: خريطة بتّ وصول خالية من القفل وحالة الانتظار المشتركة بين `Select` و`Multiplex`.
- `src/mux.rs`: `Multiplex` الفرّغ الدُفعي الموزون، و`Mux` و`DEFAULT_WEIGHT`.
- `src/oneshot.rs`: قناة استخدام مرّة واحدة `OneshotTx` و`OneshotRx` وحوض النواة `OneshotPool`.
- `src/null.rs`: طابور بثّ إغلاق بلا تخزين `NullQueue` و`CloseHandle`.
- `src/wg.rs`: `WaitGroup` و`InlineWaitGroup` و`WaitGuard`.
- `src/stream.rs`: مساعد سباق التوقيت وحالات استطلاع `AsyncStream` و`AsyncSink` القابلة لإعادة الاستخدام.
- `src/rt.rs`: وحدة خاصة تحت خاصية `rt`، تُوفِّر `TrimSpare` وخطافات استرجاع الكتَل الخاملة، ولا تُصدَّر إلا عبر جذر crate: `TrimSpare`.
- `src/ui_wake.rs`: بوابة إيقاظ واجهة المستخدم أحادية الحافة `ChanUiGate` ضمن الخاصية `rt`، تعيد استخدام `SleepGate` من [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: وحدة عدّ محليّة للخيوط لمُحدِّد الاختيار ضمن ميزة `spin-stats` (`Stats` و`take` و`record_*`).
- `examples/basic.rs`: عرض كامل لاختيار مسار حاصر وتحويل الحاصر إلى غير متزامن.
- `examples/typed_select.rs`: عرض اختيار مسار حاصر لقناة متجانسة عبر `TypedSelect`.
- `examples/mem_audit.rs` يُثبّت مُخصِّصًا عوّادًا، ويخرج لكل نوع قناة ثلاث أحداث تخصيص مكدّس دقيقة: بعد البناء، وبعد إرسال رسالة واحدة، والكتل الاحتياطية التي لا تزال محتجزة بعد الفرّغ.

## الاستخدام والواجهات

المثال الكامل التالي يتوافق مع `examples/basic.rs`:

```rust
//! عرض hio_chan المختلط الحاصر/غير المتزامن، واختيار مسار عبر Select، وتجاوز وقت rt.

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
  // 1. MPSC حاصر وSelect متعدّد القنوات عبر خيوط نظام التشغيل.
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

  // 2. منتج حاصر -> مستقبِل hio_exec غير متزامن، مع تجاوز دورة مؤقّت 4KB.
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

يعرض المثال سطرين: `blocking select received: ["alpha", "beta"]` (الترتيب يعتمد على تسلسل خيطي المنتجين) و`hybrid async value: 42`. القسم الثاني يتطلب تفعيل ميزة `rt`.

### المُنشِئات

`hio_chan::spsc` و`mpsc` و`mpmc` تصدّر كل منها الدوال التالية:

- `bounded_block(cap)`: طابور حلقي محدود، طرف إرسال حاصر وطرف استقبال حاصر.
- `bounded_async(cap)`: طابور حلقي محدود، طرف إرسال غير متزامن وطرف استقبال غير متزامن.
- `bounded_block_async(cap)`: طابور حلقي محدود، طرف إرسال حاصر وطرف استقبال غير متزامن.
- `bounded_async_block(cap)`: طابور حلقي محدود، طرف إرسال غير متزامن وطرف استقبال حاصر.
- `one_block()` و`one_async()`: طابور تسليم بسعة 1.
- `unbounded_block()` و`unbounded_async()`: طابور مقسّم غير محدود.
- `unbounded_block_fifo()` و`unbounded_async_fifo()`: متغيّر أول-يصل-أول-يخرج عالمي (`SegFifo`) للطابور المقسّم غير المحدود، يضمن ترتيب الاستقبال عبر جميع المنتجين وحتى بعد نقل المقبض بين الخيوط اعتمادًا على أرقام التذاكر؛ الثمن هو مشاركة جميع المنتجين سطر تذاكر واحد. متوفّر في كل من `mpmc` و`mpsc`.
- `bounded_local_async(cap)` و`one_local_async()` و`unbounded_local_async()`: قنوات ذاتية الخيط في `spsc` و`mpsc`، تعيد `LocalTx` و`LocalRx`.
- `mpsc` و`mpmc` توفّران أيضًا `null_block()` و`null_async()`: قناة بثّ إغلاق، تعيد `CloseHandle` وطرف الاستقبال.
- `build(flavor)` و`build_sc(flavor, rx_sc, tx_sc)` و`new::<F, S, R>()`: بناء نقاط نهاية من `Flavor` مخصَّص؛ يفرض `build_sc` بروتوكول الاستيقاظ على الطرفين.

تُعيد المُنشِّئات أزواج نقاط النهاية كاستعارات: `BlockPair<F>`، `AsyncPair<F>`، `BlockAsyncPair<F>` و`AsyncBlockPair<F>`؛ ولعقدي `spsc` و`mpsc` استعارة إضافية `LocalPair<F>` تخصّ الخيط نفسه.

`Seg` في `mpsc::unbounded_block()` و`mpsc::unbounded_async()` و`mpsc::unbounded_local_async()` طابور غير محدود مقسّم عبر خيوط المنتجين: الإرسال داخل خيط منتج واحد يلتزم بأول-يصل-أول-يخرج، أما بين منتجات مختلفة فلا ضمان للترتيب. التقسيم يعتمد على الخيط وليس على مقبض الإرسال، لذا عند نقل مقبض `MTx` أو `MAsyncTx` إلى خيط آخر، قد تصل رسائله السابقة بعد رسائل الخيط الجديد. للحفاظ على ترتيب مقبض واحد بعد النقل بين الخيوط، ثبّت هذا المقبض على خيط واحد للإرسال، أو زامن الإرسال بنفسك.

عند الحاجة إلى ترتيب عالمي، استخدم `mpsc::unbounded_block_fifo()` أو `mpsc::unbounded_async_fifo()` (`SegFifo`): يحتفظ بسلسلة تذاكر مفردة، فيرى المستقبِل رسائل جميع المنتجين بترتيب الإرسال، ولا يختلّ الترتيب عند نقل المقبض بين الخيوط؛ الثمن هو أن كل منتج يتنافس على سطر كاش التذاكر نفسه مع كل رسالة، وينخفض الأداء مع زيادة عدد المنتجين. عند أولوية الأداء والاعتماد على الترتيب داخل خيط واحد فقط، استخدم `Seg` الافتراضي.

`Seg` في `mpmc::unbounded_block()` و`mpmc::unbounded_async()` تقسّم أيضًا عبر خيوط المنتجين: 16 مسارًا مستقلًا من نوع `MpmcSeg` يعالج كل منها منتجَين ومستهلكَين متعددين، ويستكشف المستهلكون المسارات بالتناوب. أول-يصل-أول-يخرج داخل خيط منتج، بلا ترتيب بين منتجات مختلفة؛ تأثير نقل المقبض بين الخيوط كما في `mpsc`. عند الحاجة إلى ترتيب مقبض واحد عبر الخيوط أو ترتيب تذاكر عالمي، استخدم `mpmc::unbounded_block_fifo()` و`mpmc::unbounded_async_fifo()` (`SegFifo`)، الذي يعود لسلسلة `tail`/`head` مفردة، والثمن أن جميع الخيوط تتنافس على سطر تذاكر واحد.

مسارات الـ 16 في `Seg` الافتراضيين تُثبَّت عند الحاجة، وتخزّن كل مسار كتلة احتياطية واحدة / اثنتين فقط؛ الذاكرة المقيمّة لقناة فارغة تقارب 1.2 KB (MPSC) و0.9 KB (MPMC)، ومسار `SegFifo` مفرد يقارب 2.0 KB و1.4 KB (حِمل `u64`). المسارات غير المستخدمة لا تخصص كتل رسائل؛ يُثبَّت الغلاف وتُخصَّص أول كتلة عند أول إرسال في كل مسار منتج (غلاف 512 بايت، كتلة 2072/1024 بايت بحِمل `u64`)؛ يستكشف المستهلكون عبر خريطة بتّ `used`، ومنتج واحد يقع في مسار رقم عالٍ يُستكشف مرة واحدة فقط. عند كثرة القنوات وقلّة خيوط الإرسال، يُفضَّل `Ring` أو `SegFifo`.

### نقاط النهاية الحاصرة

تُوفِّر `Tx` و`MTx` كلًّا من `try_send`، `send`، `send_timeout`، `send_batch` و`send_batch_vec`؛ وتُوفِّر `Rx` و`MRx` كلًّا من `try_recv`، `recv`، `recv_timeout`، `recv_batch`، `try_iter` و`iter`.

كلا الطرفين يوفّران الاستعلام عن `len` و`cap` و`is_empty` و`is_full` و`is_closed` و`tx_cnt` و`rx_cnt`، و`into_async` لتحويل إلى نقطة نهاية غير متزامنة. `downgrade` في `MTx` و`MRx` يعيد `WeakTx` و`WeakRx`؛ المقابض الضعيفة لا تمدّد عمر القناة.

### نقاط النهاية غير المتزامنة

تُوفِّر `AsyncTx` و`MAsyncTx` و`AsyncRx` و`MAsyncRx` كلًّا من `try_send`، `send`، `try_recv`، `recv`، `try_send_batch`، `try_recv_batch`، فضلًا عن `send_with_timer` و`recv_with_timer`. بعد تفعيل `rt` تُضاف `send_timeout`، `recv_timeout`، `bind_ui_wake` و`register_reclaim`. يُعيد `downgrade` على `MAsyncTx` و`MAsyncRx` مقابض `WeakAsyncTx` و`WeakAsyncRx`، ولا تمُدّ المقابض الضعيفة عمر القناة.

`AsyncTx` و`AsyncRx` يستخدمان سجلَّ فتحة انتظارٍ واحدة، وتستحوذ `send` و`recv` ومتغيِّراتهما المؤقَّتة حصريًّا على `&mut self`، فلا يمكن لنفس الطرف وجود مستقبل معلق إلا واحد؛ أما `MAsyncTx` و`MAsyncRx` فتستخدمان سجلَّ متوقِّعين متعدِّد، ولا تزالان على `&self`، ويتيحان الانتظار بالتوازي.

`AsyncStream` و`AsyncSink` تستحوذان عند الإنشاء حصريًّا على `AsyncRx` و`AsyncTx` على التوالي (`new(&mut rx)` و`new(&mut tx)`)، وتُحفظ حالة المستقبل عبر الاستطلاعات، لتمكين حلقة `select` من استطلاع الإرسال والاستقبال تكرارًا.

### قنوات ذاتية الخيط

عند استخدام الطرفين في خيط واحد، أسوار بروتوكول الاستيقاظ عبءٌ فقط. مُنشِئات مثل `spsc::bounded_local_async` و`mpsc::bounded_local_async` تعيد `LocalTx` و`LocalRx`، حيث `PhantomData<Rc<()>>` يجعل النقاط النهاية والمستقبِلات الناتجة عن `send` و`recv` كلها `!Send`؛ يُرفض النقل بين الخيوط من المُترجم، فتتخطّى النواة `sc_fence` و`light_barrier` وأسوار حافة التوقّف.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// داخل نفس الخيط يمكن الإرسال والاستقبال غير الحاصر مباشرة، وعند التبديل لا يُستوقف أبدًا.
tx.try_send(1).expect("There is space");
assert_eq!(rx.try_recv().expect("Queued"), 1);

// عندما يكون الحلقي ممتلئًا، يسجّل مستقبَل الإرسال استيقاظًا وينتظر خروج الطرف المقابل من الخيط نفسه.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` يوفّر `try_send` و`send` و`try_send_batch` والاستعلام عن الحالة؛ `LocalRx` يوفّر `try_recv` و`recv` و`try_recv_batch` والاستعلام عن الحالة. `LocalTx` في `mpsc` قابل للنسخ داخل نفس الخيط، بينما غير قابل للنسخ في `spsc`.

نقاط النهاية ذاتية الخيط لا توفّر إرسالًا/استقبالًا حاصرًا، أو `into_blocking`، أو مقابض ضعيفة، أو تسجيل `Select`، أو `register_reclaim`: هذه الواجهات تنتقل بالنواة إلى خيط آخر أو تُدخل حدًّا بين خيوط، مما يتعارض مع فرضية خلوّ الأسوار.

### بروتوكول الاستيقاظ

توجد للطرفيات العابرة للخيوط مساران لإغلاق حافتَي ديكير، يُختار عند الإنشاء واحدٌ منهما بحسب المنصة والسعة (`shared::async_sc` / `shared::async_sc_bounded`)؛ وتلتزم الأطراف المحظورة والأطراف غير المتزامنة القاعدة نفسها، ولا يُثبِّت البناء المختلط الطرف المحظور على الجانب غير المتماثل إلا في هذه الحالة:

- غير متماثل: في المسار الساخن، المنتج ينفّذ فقط `light_barrier`؛ على Linux (عند تسجيل `MEMBARRIER_CMD_PRIVATE_EXPEDITED`) أو Windows يكون ذلك `compiler_fence`، أي صفر أسوار عتادية لكل رسالة؛ الجهة الواقفة تدفع `heavy_barrier` مستوى العملية مرة واحدة (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- متماثل SC: كل طرف ينفّذ `fence(SeqCst)` مرة واحدة بين الإصدار والاستكشاف، بنحو 7.5 نانوثانية لكل رسالة، لكن التوقّف لا يتطلب تحديثًا مستوى العملية.

المخطط غير المتماثل يُوفّر حاجزين في كل رسالة، والتكلفة فقط عند الركن الفعلي. عند انخفاض معدل الركن يكون أسرع (سيناريوهات الإنتاجية −25٪ −44٪)، لكن عند كثافة الركن يخسر بمقدار 1.5–1.6× (شكل بينغ-بونغ بسعة 1). لذلك القيمة الافتراضية لنقاط النهاية المحدودة هي: `cap <= ASYNC_SC_MAX_BOUND` (256) يعتمد SC، و`cap > 256` ونقاط النهاية غير المحدودة تعتمد بروتوكول غير المتماثل الافتراضي للمنصة؛ و`Multiplex` يختار الجانب لكل تدفق حسب سعته. سيناريوهات `chan/rt_*_park` تتضمن سطور مقارنة بـ `_asym`، وسيناريوهات `chan/rt_*_b100` تتضمن سطور مقارنة بـ `_sc`، و`./tool/benchGuard.js` تستخدم وسطي النسبة بين قيمتهما لحراسة طرفي هذه القاعدة.

### اختيار المسار

`Select::new(mode)` ينشئ المحدِّد، وتُرجع `add` قيمة `Result<usize, SelectError>`، وعند النجاح تحمل رقم الفتحة؛ بينما تُلغي `remove` التسجيل، ويُحصي `active_cnt` القنوات المسجَّلة. يشغل طرف الاستقبال نفسه فتحةً واحدةً على الأكثر في المحدِّد، ولا يمكن لطرف استقبالٍ بمُتوقِّعٍ واحد (SPSC/MPSC) الارتباط إلا بمُحدِّدٍ واحد في الوقت نفسه؛ ويؤدي انتهاك أيٍّ من القيدَين إلى إرجاع `SelectError::AlreadySelected`، مع بقاء الارتباط الأصلي دون تغيير. أما طرف استقبالٍ بمتوقِّعين متعدِّد (MPMC) فيمكن مشاركته بين مُحدِّدات متعدِّدة. ويسجِّل المحدِّد على الأكثر `sel_state::SLOT_CAP` فتحةً، وعند التجاوز تُرجع `add` قيمة `SelectError::Full`؛ ولا يغيِّر استدعاء `add` المرفوض خريطة البتات الجاهزة، كما أن تكلفة التسجيل مستقلة عن عدد القنوات المسجَّلة.

الانتظار الحاصر يستخدم `try_select` و`select` و`select_timeout`؛ الانتظار غير المتزامن يستخدم `select_async` و`select_with_timer`، و`select_timeout_async` يعيد دورة المؤقّت تحت `rt`. `Rr` و`Rand` و`Bias` في `SelectMode` تحدد ترتيب الاستكشاف عند جاهزية قنوات متعدّدة معًا.

`SelectToken::slot_idx` يقرأ رقم الخانة، و`recv` يستخرج الرسالة من طرف الاستقبال المقابل؛ إذا فُكّ الكاشف دون استهلاك يُحرَّر الخانة المحجوزة.

`state` تُرجع `sel_state::SelState` المُشترَك بين المُحدِّد وجميع القنوات؛ ويمكن للخيوط الأُخرى استعمالها لمراقبة حالة الانتظار (`is_waiting_sc`)، إذ لا يعبر المُحدِّد نفسه حدود الخيوط.

عند تطابق أنواع الأطراف المستقبِلة المتعددة، يمكن استخدام `TypedSelect`: فهو يثبّت نوع الطرف المستقبِل في التوقيع، وعند التشغيل يعمل كـ`Select` بوضع `SelectMode::Rr`، مع تطابق كامل في الخانات وخريطة البتات ومسح الأنواع المتجانسة وبروتوكول الإيقاظ؛ أما معامل النوع فلا يقوم سوى برفض الأطراف المستقبِلة غير المتجانسة في وقت الترجمة. تتطابق الواجهة مع `Select`: `add` و`remove` و`active_cnt` و`try_select` و`select` و`select_timeout` و`select_async` و`select_with_timer`، ويُضاف في `rt` أيضاً `select_timeout_async`. تُرجع `TypedToken::slot_idx` فهرس الخانة، وتُخرج `recv(&R)` الرسالة.

العرض التالي يتوافق مع `examples/typed_select.rs`:

```rust
//! يُوضِّح هذا المثال استخدام `TypedSelect` ذا النوع المُثبَّت على قنوات من الفئة نفسها.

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

`Multiplex::new()` يُنشئ مُركّب متعدّد التدفّقات متجانسًا، و`bounded_tx` و`bounded_tx_with_weight` تُربط طرف الإرسال وتعيد `MTx`. الفرّغ الحاصر يستخدم `try_recv` و`recv` و`recv_timeout`؛ الفرّغ غير المتزامن يستخدم `recv_async` و`recv_with_timer`، و`recv_timeout_async` يعيد دورة المؤقّت تحت `rt`. كل قناة تفرّغ حتى عدد رسائل الوزن في كل دورة، و`DEFAULT_WEIGHT` يساوي 128.

### قناة الاستخدام مرّة واحدة

تُرجع `oneshot::channel()` الزوج `(OneshotTx, OneshotRx)`. لا يمكن استدعاء `send(self, val)` في الطرف المُرسِل سوى مرة واحدة؛ يقرأ الطرف المستقبِل بشكل حاصر باستخدام `try_recv` أو `recv` أو `recv_timeout`، أو يمكن معالجته مباشرةً كـ`Future` أو استدعاء `recv_with_timer` للانتظار غير المتزامن؛ وبعد تفعيل `rt` يتوفر `recv_timeout_async` و`bind_ui_wake`.

`OneshotPool::new(cap)` يخزّن مؤقتًا حتى `cap` نواة، و`channel()` يأخذ منها ويُعيدها بعد الإكمال، والطلبات اللاحقة تفضّل إعادة استخدام النوى المخزّنة.

### بثّ الإغلاق

`mpsc::null_block()` و`mpsc::null_async()` و`mpmc::null_block()` و`mpmc::null_async()` تعيد `CloseHandle` وطرف الاستقبال.

`CloseHandle` قابلة للاستنساخ، وتُرجع `tx_cnt` عدد المقابض المتبقِّية، بينما تستهلك `close` المقبض الحالي صراحةً؛ وتُبلِّغ `is_closed` الخاصة بمقبض طرف الإرسال عما إذا كانت جميع أطراف الاستقبال قد خرجت. وعند تحرير آخر مقبض، تُرجع `recv` الخاصة بطرف الاستقبال خطأ الإغلاق.

### مجموعات الانتظار

تنشئ `WaitGroup::new` و`with_data` و`with_threshold` مجموعة انتظار؛ يُنتج `guard` كائن `WaitGuard`، يُناقِص العدّاد عند تدمير الحارس؛ يُعدِّل `set_threshold` عتبة الإيقاظ ديناميكياً؛ تُستخدم `cnt` و`is_ready` و`data` و`wait` و`wait_timeout` و`wait_async` للاستعلام والانتظار، وبعد تفعيل `rt` يتوفر أيضاً `bind_ui_wake`.

`InlineWaitGroup` يحدّد الحدّ عبر عامّة ثابتة، ويوفّر `add` و`done` و`done_many` و`cnt` و`is_ready` و`wait` و`wait_timeout`، ويمكن تضمينه داخل بنية.

### قياس الذاكرة

`examples/mem_audit.rs` يُثبّت مُخصِّصًا عوّادًا، ويخرج لكل نوع قناة ثلاث أحداث تخصيص مكدّس دقيقة: بعد البناء، وبعد إرسال رسالة واحدة، والكتل الاحتياطية التي لا تزال محتجزة بعد الفرّغ.

```sh
cargo run -p hio_chan --example mem_audit
```

الجزء المضمّن يُخرَج منفردًا عبر `size_of`. الحلقيات المحدودة وكتل الرسائل تعتمد بالأساس على جزء المكدّس، بينما المقابض ومحازي المسارات الموزونة تعتمد بالأساس على الجزء المضمّن.

### العمليات الموحّدة والأخطاء

`BlockTx` و`BlockRx` و`AsyncTxOp` و`AsyncRxOp` تُمكّن الكود العامّ من معالجة نقاط النهاية المتشابهة بشكل موحد.

الأخطاء مُصنَّفة حسب العملية: `TrySendErr` له `Full` و`Closed`، و`SendErr` يعني إغلاق جميع نقاط الاستقبال، و`SendTimeoutErr` له `Timeout` و`Closed`، و`TryRecvErr` له `Empty` و`Closed`، و`RecvErr` يعني إغلاق جميع نقاط الإرسال، و`RecvTimeoutErr` له `Timeout` و`Closed`. جميع أخطاء الإرسال الفاشلة تستردّ الرسالة عبر `into_inner`.

## تفاصيل تقييم الأداء

${ ./bench/detail.md }
