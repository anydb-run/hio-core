# hio_exec

hio को single-core शिड्युलिङ कर्नेल। एउटा प्रक्रिया प्रणाली thread ले एउटा execution core लाई स्वतन्त्र रूपमा नियुक्त गर्छ; task, ready queue, time wheel र blocking pool सबै त्यो thread को सवारीमा हुन्छन्। शिड्युलिङ hot path मा lock लाग्दैन, atomic instruction पनि जारी हुँदैन।

यसले माथिल्लो स्तरलाई तीन कुरा दिन्छ: टास्क सिर्जना गरेर जागाउने, डेडलाइन अनुसार टास्क जागाउने, र ब्लकिङ कललाई कोर-बाहिर थ्रेडमा हनदिने। कम्प्लिशन इभेन्ट कलकर्ताको ड्राइभरले पठाउँछ, त्यसैले एउटै कर्नल वास्तविक प्लेटफर्म ड्राइभरमा पनि चल्छ र शुद्ध मेमोरी-आधारित निर्धारित परीक्षण ब्याकएन्डमा पनि।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मूल विशेषताहरू

- बाइएज रिफरेन्स काउन्टिङ: ५६ बाइट टास्क हेडर मालिक थ्रेडमा साधारण काउन्टर प्रयोग गर्छ; केवल क्रस-कोर क्लोन हुने वेकरहरू मात्र रिमोट काउन्टरको मार्ग लिन्छन्। स्थानीय जागर्‍ने, क्लोनिङ र रिलीज सबै साधारण राइट/रीड हुन्।
- पेजिङ task slot: 128 देखि 2048 byte सम्म पाँच-स्तरीय size class 16 byte align गरी 16 KiB page बाट खण्डित हुन्छ; प्रत्येक core ले free block को cache राख्छ, derive र complete को hot path मा atomic instruction जारी हुँदैन, task को सञ्जीवनकालमा address परिवर्तन हुँदैन; पुरो page को block सबै return हुँदा page सिधै global allocator मा फिर्ता हुन्छ, एक 1 Hz tick लगातार unused size class ले cached block page मा flush गर्छ, idle core ले लामो समयसम्म memory को कब्जा राख्दैन। 16 byte भन्दा ठूलो align आवश्यकता भएका future ले स्वतन्त्र heap allocation मा फर्कन्छन्।
- zero-atomic root wakeup: `block_on` root future को waker ले reference count र wake bit लाई owner thread को साधारण cell मा राख्छ; local wakeup, clone र release मा atomic instruction जारी हुँदैन; अर्को thread मा clone गरिएको waker मात्र strong reference मा upgrade हुन्छ र atomic field मार्फत notify loop चलाउँछ। Cross-core wakeup एउटा lock-free hook slot बाट जारी हुन्छ, हरेक wakeup को लागि lock लाग्दैन; shutdown signal मा पहिले in-flight cross-core signal को समाप्ति पर्खिन्छ, अनि बाँकी local reference लाई strong reference count मा बदलिन्छ, ढिलो waker अन्तिम thread ले release गर्दा reclaim हुन्छ।
- एक-पटक entry loop: executor ले हरेक round मा एकपटक मात्र context entry गर्छ; wakeup ticket, time advance र task drive सबै एउटै entry state share गर्छन्; timer रहिएकै round मा 64-round tick मा lazy sampling द्वारा clock reclaim हुन्छ, idle वा शुद्ध local loop ले हरेक round मा clock call गर्दैन।
- remote-wakeup-driven adaptive spin: वास्तवमै cross-core मा ticket backflow गरेको हुनु, वा root future ले remote wakeup observe गरेको हुनु—यी दुईमा मात्र spin budget `SHORT_SPIN_CNT` मा reset हुन्छ; हरेक spin मा काम नपाइएमा अर्धमा घट्छ। शुद्ध single-core I/O loop ले kernel wait अगावै zero spin राख्छ, remote producer burst मा तुरुन्तै त्यसपछिको wakeup पकच्छ।
- task ले reference grasp गर्दैन: core context बाट derive गरिएका task ले context number, inbox pointer र generation मात्र record गर्छन्; create र release दुवैमा reference count एक-एक बचत हुन्छ; cross-core ticket सिधै त्यो inbox मा land गर्छ, global registry scan गर्दैन। Inbox generation बाट reuse हुन्छ, expired ticket sender मा फिर्ता हुन्छ, त्यसैले late waker ले नयाँ context मा write गर्दैन।
- 제रो-एलोकेशन रेडी क्यु: २ KB फिक्स्ड रिंग प्रथम-स्तरीय क्यासमै स्थायी रूपमा रहन्छ, साथै एउटा रिसेन्ट-वेक स्लट र टास्क-हेडर फिल्ड रिउज गर्ने इन्वेसिभ ओभरफ्लो लिस्ट पनि छ; फ्लडको पछि क्यु फिक्स्ड अपुनिङमा फर्किन्छ।
- स्थिर-समय टाइमर: चार-स्तरीय 64-स्लट बिटम्याप समय-चक्रले कुल 4 KB ओगट्छ; अर्को समाप्ति समय बिटम्याप घुमाउने र अन्त्य-शून्य गन्ने एकै पटकको गणनाबाट निकालिन्छ, र खाली स्लटहरू सबै छोडिन्छन्; साथै, मौकामै पुनःस्थापना र रद्द गर्न सकिने स्वतन्त्र `TimerSlot` पनि उपलब्ध छ। `with_tick_ns` ले स्केललाई 250 µs वा 500 µs मा परिवर्तन गर्न सक्छ; चार-स्तरीय 64-स्लट लेआउट र 4 KB ओगाट नपरिवर्तन रहन्छ, तर पुरै चक्रले देखाउन सक्ने अधिकतम अवधि स्केल सँगै घट्छ; उप-स्केल समाप्ति समयले सटीक न्यानोसेकन्ड फास्ट-पथ अपनाउँछ, समय नपुगेसम्म लिङ्क्ड लिस्टलाई अलिचलित राखिन्छ, र स्तर-पार हुँदा समाप्त भएको पुरै लिङ्क्ड लिस्टलाई समूहमै पुनःवितरण गरिन्छ; एउटै स्लटभित्र FIFO क्रम कायम रहन्छ। सामूहिक रद्दीकरणले वर्तमान न्यूनतम मान हटाएपछि एकपटक मात्र पुनःगणना गर्छ, जसले प्रत्येकलाई छुट्टाछुट्टै पुनःस्क्यान गर्नुपर्ने अवस्था टार्छ।
- लेजी वाल-क्लक र जागृतिपछिका हुक: `now_ns` / `now_ms` ले प्रत्येक चक्रको निष्पादकले क्यास गरेको मोनोटोनिक क्लक पढ्छ; `wall_clock_us` / `wall_clock_ms` ले लेजी कलिब्रेसनमार्फत उच्च-आवृत्ति `clock_gettime` सिस्टम कल टार्छ; `register_wake_hook` ले कनेक्सन पूल वा स्टेट मेसिनले कर्नेलबाट जागृत भएर फर्केपछि कम-ओभरहेड कलब्याकहरू पुष्टि-आधारमा दर्ता गर्न दिन्छ।
- भारित समूह सञ्चयन: सहायक सञ्चयन समूहहरूले न्यूनतम स्केल गरिएको आभासी सञ्चालन समयका आधारमा उत्कृष्ट छनोट गर्छन्; हिस्सा रूपान्तरणका लागि पूर्वगणना गरिएका फिक्स्ड-पोइन्ट व्युत्क्रमहरू प्रयोग गरिन्छन् — एक गुणन-सञ्चय र एक दायाँ-सर्ले शुल्क गणना पूरा हुन्छ, अब पूर्णाङ्क भाग गर्नुपर्दैन; प्रत्येक पोलिङमा वाल-क्लकको अन्तरअनुसार शुल्क लिइन्छ, एउटै शुल्कको माथिल्लो सीमा सहकार्यात्मक स्लाइस हो, कोर थ्रेडलाई OS ले प्रीएम्प्ट गरेको समय प्रीएम्प्ट गरिएको समूहमा गनिन्न; `poll` भित्रको वास्तविक ब्लकिङलाई पनि एउटै स्लाइस मात्र गनिन्छ, किनकि त्यसले पुरै कोर एकाधिकारमा लिएको छ र ब्लकिङ कार्यलाई मूलतः ब्लकिङ पूलले सम्हाल्नुपर्छ; सहायक समूह कहिल्यै प्रयोग नभएका कोरहरूले निष्क्रियता-पुनःस्थापना पूर्ण रूपमा छोड्छन्।
- idle memory reclamation: 1 Hz reclaim hook loop सँगै advance हुन्छ; slot table, buffer pool वा driver ले यसबाट idle physical memory return गर्न सक्छन्, dedicated timer task आवश्यक पर्दैन; hook generation-tagged dense slot table मा store हुन्छ, deregistration र liveness check दुवै constant time हुन्छन्, tick snapshot ले same buffer reuse गर्छ, stable runtime मा allocation हुँदैन; task slot table को idle size class पनि यो tick मा hang हुन्छ, र वास्तवमै cached block भएमा मात्र next reclaim time spinning upper limit मा include हुन्छ।
- lazy-start blocking pool: पहिलो blocking task ले मात्र worker thread create गर्छ; idle timeout पछि thread आफैँ exit गर्छ, blocking capability प्रयोग नगरिएको core मा thread रहँदैन; result lock-free single-value channel बाट फिर्ता हुन्छ, waiting side poll गर्दा lock लाग्दैन, cancellation र pool shutdown दुवै स्पष्ट error मा बदलिन्छन्।
- क्रमबद्ध शटडाउन: एक्जेक्युटरले पहिले रुट वेक बन्द गर्छ, त्यसपछि सक्रिय टास्कहरू कान्सल गर्छ, टाइम वुल खाली गर्छ, वर्क थ्रेडहरू मिलाउँछ, र अन्त्यमा ड्राइभर रिलीज गर्छ; ढिलो आउने वेकहरू बन्द भएको सिग्नलमा मात्र हित गर्छन्।
- `no_std` + `alloc` दुई-ट्रक: default `std` feature ले system clock, blocking thread pool र standard library error conversion प्रदान गर्छ; default feature off गरपछि, scheduling kernel, time wheel र ticket inbox पूर्ण compile हुन्छ, local state एउटा unified slot interface ले carry गर्छ; bare-metal platform ले `register_bare_tls_hook` बाट "current core number + per-core slot pointer" callback register गर्न सक्छ, register नगरिएकोमा core 0 को built-in static slot मा fall back हुन्छ।

## फाइल लेआउट

- `src/lib.rs`: प्याकेज-स्तरीय अवलोकन र सार्वजनिक इन्टरफेसहरूको निर्यात।
- `src/task/`: कार्य-हेडर, बायासित सन्दर्भ-गणना, स्टेट मेसिन र आदिम कार्य-ह्यान्डलहरू।
- `src/slab.rs`: प्रतिकोर आकार-वर्गका कार्य-स्लट क्यास, 16 KiB पेज-खण्ड र पेज-स्तरीय पुनर्प्राप्ति।
- `src/tls.rs`: कोर-स्थानीय अवस्थाका एकीकृत स्लटहरू, होस्ट थ्रेड-स्थानीय र ब्यार-मेटल स्लट कलब्याकहरू।
- `src/cold_mutex.rs`: कोल्ड-पाथ परस्पर-अपवर्जन: होस्ट `Mutex` वा ब्यार-मेटल एक-बाइट स्पिन-लक।
- `src/portable.rs`: प्यानिङ समापन, सन्दर्भ-गणना ओभरफ्लोले समाप्त गर्ने र यील्ड-ब्याक।
- `src/waker.rs`: द्वि-मार्गी जागृति तालिका, उधारमा लिएका वेकरहरू र कोर-पार टिकट इनबक्सहरू।
- `src/queue/`: तयारी रिङ, ओभरफ्लो लिङ्क्ड लिस्ट, सहकार्यात्मक बजेट र कोर सन्दर्भ।
- `src/sched/`：समय-खण्ड सहयोगात्मक प्रीएम्प्सन र भारित निष्पक्ष कतारहरू (`SchedGroup`, `maybe_yield`, `need_preempt`)।
- `src/timer/`：समय-चक्र, निद्रा र टाइमआउट प्रिमिटिभहरू, आवधिक टाइमिङ, स्थानमै पुनःइंस्टल गर्न सकिने `TimerSlot`, 1 Hz रिक्लेममेन्ट हुक (`ReclaimSlot`) र जगाएपछि चल्ने हुक।
- `src/blocking.rs`: आवश्यकतानुसार सिर्जना हुने र निष्क्रिय हुँदा बाहिरिने ब्लकिङ थ्रेड-पूल (केवल `std` मा)।
- `src/blocking_job.rs`：ब्लकिङ कार्यको टाइप-एरेज युनिट, परिणामको एकल-मान स्लट र `BlockingHandle` (केवल `std`)।
- `src/stack.rs`：कार्य-थ्रेड स्ट्याकको तल्लो सीमा गणना (`worker_stack_byte`, केवल `std`)।
- `src/exec/`: निष्पादक लूप, सिस्टम क्लक र बन्द हुने क्रम।
- `src/step.rs`：होस्ट इभेन्ट लूपका लागि गैर-ब्लकिङ एक-चरणीय ड्राइभ ब्रिज (`Executor::poll_step`, `StepOutcome`)।
- `src/fast_wake.rs`：तीन-अवस्था कोर निद्राको एज-गेटेड `CoreState` र शून्य-एटोमिक प्रत्यक्ष जगाउने ह्यान्डल `TaskWakeRef`।
- `src/ui_wake.rs`：थ्रेडहरूबीच एज-संयोजन गर्ने होस्ट UI जगाउने ब्रिज `UiWakeBridge`।
- `src/join.rs`: कार्य-जोडने ह्यान्डल र परिणाम विस्तार।
- `src/comb.rs`: शून्य-आवंटन भएका `join`, `try_join`, `select` र `Either`।
- `src/error.rs`: कार्य असफल हुनुका कारणहरू।
- `examples/exec_loop.rs`: पूर्ण प्रदर्शन: व्युत्पन्न कार्यहरू, यील्डिङ, टाइमरिङ, ब्लकिङ र बन्द हुँदाको सफाइ।

## प्रयोग र इन्टरफेस

```rust
//! deterministic mock backend मा एक `Executor` चलाइन्छ: task derive,
//! cooperative yield, sleep, interval र timeout wait, एउटा
//! blocking closure offload, 1 Hz reclaim hook mount, र executor destruct
//! समयमा background task cancel हुने demonstration।

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// प्राप्त भएको reclaim tick संख्या गणना गर्छ।
struct TickHook {
  /// प्राप्त tick संख्या।
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// यसको grasp गर्ने future drop हुँदा एउटा flag set गर्छ।
struct DropProbe {
  /// मुख्य thread सँग share गरिएको flag।
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// collect गरिएको value को demonstration।
struct Summary {
  /// derived task को output, `JoinResultExt` बाट पढिन्छ।
  joined: u32,
  /// free entry बाट derive गरिएको task output।
  nested: u32,
  /// offload गरिएको blocking closure output।
  offloaded: u32,
  /// root future sleep समयमा प्राप्त reclaim tick संख्या।
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // derived task ले value produce गर्नु अगावै तीनपटक yield गर्छ।
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry ले current thread को entry context मा pointer राख्छ।
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure core बाहिर run हुन्छ, र loop बाट result report गर्छ।
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // हरेक period मा एक tick, same 4 KB time wheel ले supply गर्छ।
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // inner sleep ले deadline cross गर्छ, त्यसैले race मा timeout पहिले हुन्छ।
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // cancel गरिएको task ले cancel report गर्छ, value return गर्दैन।
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // simulated clock ले एक interval cross पछि, 1 Hz hook trigger हुन्छ।
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // background task यहाँ park हुन्छ; executor drop गर्दा cancel हुन्छ।
    // probe ले future capture गर्छ, त्यसैले poll नगरिएको task ले पनि drop गर्छ।
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

पूर्ण डेमो `examples/exec_loop.rs` मा हेर्नुहोस्, जुन निर्धारित परीक्षण ब्याकएन्डमा चल्छ।

## इन्टरफेस

### एक्जेक्युटर

`Executor<D, C = SystemClock>` ले `std` अन्तर्गत डिफल्ट रूपमा सिस्टम क्लकसँग बाँधिन्छ र एउटा कोर सन्दर्भलाई एउटा ड्राइभरसँग जोड्छ; बेयर-मेटल `not(feature = "std")` मा सिस्टम क्लक नभएकाले `Executor<D, C>` ले क्लकको प्रकार स्पष्ट रूपमा दिनुपर्छ। एउटै जेनेरिक कार्यान्वयनले दुवै बिल्डलाई सम्हाल्छ, र लूप तथा बन्द हुने क्रम केवल एकपटक लेखिन्छ।

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`：क्रमशः सिस्टम क्लक (डिफल्ट वा निर्दिष्ट टिक अवधिसहित), ड्राइभरको आफ्नै क्लक वा कुनै पनि क्लक प्रयोग गरेर निर्माण गर्छन्; `new` र `with_tick_ns` केवल `std` अन्तर्गत उपलब्ध छन्।
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`：ड्राइभर, कोर सन्दर्भ, लूप जगाउने ह्यान्डल प्राप्त गर्ने, सन्दर्भमा प्रवेश गर्ने वा सो कोरको `CoreState` निद्रा-एज गेटिङ प्राप्त गर्ने कार्यहरू।
- `spawn`, `spawn_in`, `set_group_share`, `group_share`：डिफल्ट समूह वा निर्दिष्ट `SchedGroup` मा कार्यहरू स्पन गर्ने तथा शेड्युलिङ समूहको हिस्सा सेट वा पढ्ने कार्यहरू।
- `spawn_blocking`, `set_blocking_cfg`：ब्लकिङ क्लोजर पेस गर्ने र पूल सिर्जनाअघि त्यसको कन्फिगरेसन सेट गर्ने कार्यहरू; यी दुवै केवल `std` अन्तर्गत उपलब्ध छन्।
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`：पोलिङ बजेट स्थापन वा पढ्ने कार्यहरू; `PollBudget` लाई सहयोगात्मक कार्य बजेट र यूजर-स्पेस बिजी-पोलिङ बजेटमा विभाजन गरिन्छ। `from_mode` ले `PollMode::BusyPoll` लाई `MAX_BUSY_POLL_US` (50 µs) नाघ्ने नभएको स्पिन विन्डोमा म्याप गर्छ, जबकि बाँकी प्रतीक्षा रणनीतिहरूले इन्टरप्ट बजेट कायम राख्छन्; `set_backoff_from_profile` ले हार्डवेयर प्रोफाइलको स्पिन र यील्ड गहिराइलाई वैश्विक ब्याकअफ कन्फिगरेसनमा लेख्छ।
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`：1 Hz रिक्लेममेन्ट हुक वा ब्लकिङ प्रतीक्षा सकिएपछि चल्ने जगाउने कलब्याक थप्ने वा हटाउने कार्यहरू।
- `set_ui_wake`, `clear_ui_wake`：`UiWakeBridge` स्थापन वा हटाउने कार्यहरू; दूरस्थ जगाउने क्रममा होस्ट UI इभेन्ट लूपलाई एकसाथ सक्रिय गर्छन् र प्रत्येक `poll_step` सुरु हुँदा एज ल्याचलाई स्वचालित रूपमा पुनःइंस्टल गर्छन्।
- `block_on`: root future चलाउँछ। हरेक round मा पहिले cross-core ticket clear, time wheel र reclaim tick advance, एक round cooperative budget run गर्छ; single-core fast path local queue, pending ticket वा root wakeup मा अझै काम भए तुरुन्तै next round मा entry गर्छ, तीनै empty हुँदा मात्र wait गर्छ। Timer रहिएकै र driver को `has_dirty_reclaim()` false भए `None` pass गरी infinite block गर्छ, अरु nearest deadline बाट bounded wait गर्छ। Local empty queue check ले length count मात्र read गर्छ, ready ring scan गर्दैन। Time wheel मा deadline रहिएकै, reclaim hook रहिएकै र driver clean भए round मा clock read skip गर्छ, reading ले last advance स्थितिमा राखिन्छ; यसपछि mount गरिएका relative deadline र periodic tick ले clock बाट reading refresh गरी absolute time मा parse गर्छ। आफ्नै driver को future भित्र re-enter गर्दा सिधै error report हुन्छ।
- `poll_step`：स्थानीय बजेटको एउटा चरण गैर-ब्लकिङ रूपमा अघि बढाउँछ; I/O सङ्कलनका लागि कडाइका साथ `Duration::ZERO` प्रयोग गरेर कल गर्ने थ्रेडलाई ब्लक गर्दैन। होस्ट UI इभेन्ट लूपले अर्को शेड्युलिङ तय गर्न सकोस् भनेर `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` फिर्ता गर्छ।
- `Clock` र `LocalSpawn` इम्प्लिमेन्ट गर्छ; डिकनस्ट्रक्टरले निश्चित क्रममा सिग्नल बन्द, टास्क कान्सल, वर्क थ्रेड जोड, र ड्राइभर रिलीज गर्छ।

`SystemClock` ले `Instant` लाई origin राख्छ, reading monotonic nanos हुन्छ, system sleep time exclude गर्छ, केवल `std` मा प्रदान गरिन्छ। Bare-metal मा caller ले `with_clock` बाट आफ्नो `Clock` pass गर्छ।

### कोर कन्टेक्स्ट र टास्क

`CoreContext` ले रेडी क्यु, एक्टिभ टास्क तालिका, टाइम वुल, क्रस-कोर टिकेट इनबक्स र ब्लकिङ पुल राख्छ।

- `new`, `with_now_ns`: शून्यबाट वा दिइएको पढाइबाट सिर्जना गर्ने।
- `enter`：`CoreGuard` डिस्ट्रक्ट हुनेसम्म सन्दर्भमा प्रवेश गर्छ; `spawn` र `spawn_in` ले डिफल्ट वा निर्दिष्ट समूहमा कार्यहरू स्पन गर्छन्; `set_group_share` र `group_share` ले समूहको हिस्सा पढ्ने वा सेट गर्ने कार्य गर्छन्।
- `drive_budget`, `drive_until_idle`, `drain_remote`: एउटा कोपरेटिभ बजेट चलाउने, इडलसम्म ड्राइभ गर्ने, वा रिमोट टिकेट मात्र प्रोसेस गर्ने।
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`：समयरेखा अघि बढाउने र त्यसलाई पूछ्ने कार्यहरू; `next_deadline_ns` ले प्रत्येक माउन्ट, अनमाउन्ट र समय अघि बढाउँदा ताजा गरिएको क्यास पढ्छ, तर यसको पूछताछले समय-चक्रलाई बोरो गर्दैन।
- `next_slab_reclaim_ns`：कार्य-स्लट खाली भएपछि रिक्लेम गर्ने अर्को 1 Hz टिक हो; क्यास्ड ब्लक उपलब्ध भएमा मात्र मान फिर्ता गर्छ; मान `u64::MAX` मा पुगेर अर्को टिक थप्दा ओभरफ्लो भएमा `None` फिर्ता गर्छ।
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` केवल `std` अन्तर्गत उपलब्ध छन्।

तयारी कतार `CoreContext::drive_budget` र `has_queued` द्वारा सञ्चालित हुन्छ; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` र `clear` क्रेटभित्रका लेआउट विवरणहरू हुन्। `drive_budget` ले `DriveStat { polled, has_more }` फर्काउँछ। `COOP_BUDGET` सार्वजनिक सहकार्यात्मक बजेट हो; रिङको क्षमता, LIFO लगातार-लिने माथिल्लो सीमा र निश्चित आकारहरू सबै क्रेटभित्रका लेआउट स्थिराङ्क हुन् र बाहिरले नामाङ्कन गर्दैन।

- फ्री इन्ट्री पोइन्टहरू：`spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` ले हाल प्रवेश गरिएको सन्दर्भमा कार्यहरू पठाउने तथा समूहको भार पूछ्ने वा समायोजन गर्ने कार्य गर्छन्।
- सहयोगी रोजा र अधिग्रहण: `yield_now` ले `YieldNow` फर्काउँछ, जुन एकपटक रोजा दिन्छ र पुनः-क्रम FIFO तिर हर्तान्छ; `maybe_yield` ले `MaybeYield` फर्काउँछ, समय-खण्ड समाप्त भएमा मात्र रोजा दिन्छ; `need_preempt`, `preempt_slice_ns` र `set_preempt_slice_ns` ले प्रत्येक कोरको सहयोगी समय-खण्ड (पूर्वव्यावस्थित `DEFAULT_PREEMPT_SLICE_NS`) पढ्ने र प्रारूपित गर्ने काम गर्छन्।
- तौल-आधारित सिड्यूलिङ समूह: `SchedGroup` (जसमा `DEFAULT`, `from_raw`, `as_u8`, `index` छन्) ले समूह संख्या पहिचान गर्छ, सीमा `MAX_SCHED_GROUP` सम्म, पूर्वव्यावस्थित तौल `DEFAULT_SHARE` हो।
- शून्य-वितरण संयोजक: `join`, `try_join`, `select` र `Either` ले अहोदाताको स्ट्याकमा स्थिर परिमाणीयहरू एकसाथ पोलिङ वा प्रतिस्पर्धा गर्छन्।
- कार्य-संरंध्य: `RawTask` ले कार्य-स्तरको सिड्यूलिङ, रद्दीकरण, जागृत गराउने र जोडने सेवा प्रदान गर्छ; `TaskSched` ले कार्यले बोकेको सिड्युलेटर करार हो, `TaskHdr` ले स्थिर ५६ बाइटको कार्य-शीर्षक हो, `current_owner_id` ले चालु नलीको स्वामित्व संख्या फर्काउँछ।

`JoinHandle<T>` wait गर्ने join task completion notification बाट FIFO end मा schedule हुन्छ, nearest wakeup slot मा होइन: just completed task को same-level task सँगै round मा सकिन सक्छ, join side पहिले run गर्ले उसलाई फेरि block गराउँछ। `JoinHandle<T>` ले `Future<Output = ExecResult<T>>` implement गर्छ, `std` मा यो alias `io::Result<T>` हो, bare-metal मा allocation-agnostic `hio_trait::IoResult<T>` हो; `is_finished`, `cancel`, `detach` र `abort` प्रदान गर्छ। `JoinResultExt` ले result मा `exec_error`, `is_cancelled`, `is_panicked` र `unwrap_or_cancel` प्रदान गर्छ, cancellation र panic लाई distinguish गर्न सकिन्छ।

### टाइमर

`TimerWheel` चार-स्तरीय बिटम्याप समय-चक्र हो; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ले माउन्टिङ, निष्क्रियकरण, अघि बढाउने र प्रश्न गर्ने कार्यहरू समेट्छन्; `SLOT_CNT` र `WHEEL_SPAN` क्रेटभित्रका लेआउट स्थिराङ्क हुन्, `NS_PER_TICK` सार्वजनिक डिफल्ट टिक-स्केल हो, `NS_PER_TICK_NZ` यसको टिक-निर्माताले प्रयोग गर्ने `NonZeroU64` रूप हो; `tick_ns` र `span_ns` ले सञ्चालनकालीन टिक-स्केल र देखाउन सकिने अधिकतम अवधि जनाउँछन्। `WHEEL_SPAN` सधैँ टिकमा गनिन्छ (2²⁴ पिक), त्यसैले `span_ns = WHEEL_SPAN × tick_ns`: डिफल्टमा 1 ms लगभग 4.7 घण्टा, 250 µs लगभग 70 मिनेट, र 125 µs लगभग 35 मिनेट हुन्छ।

`sleep` र `sleep_until` ले भित्रै `TimerNode` समावधान `Sleep` फर्काउँछन्, स्मृति वितरण हुँदैन; नोड पहिलो पोलिङमा नै स्थानीय रूपमा इनिशियलाइज हुन्छ, त्यसैले भित्रैको फ्युचर सजिलै तयार भइसकेको अवस्थामा र कहिल्यै पनि पोल हुन नसक्ने `Timeout` ले समय-सीमा वर्णन मात्र लेख्छ, नोड निर्माण गर्दैन, `node` ले आफ्नो पहिलो पोलिङअघि `None` फर्काउँछ। `timeout` र `timeout_at` ले `Timeout<F>` फर्काउँछन्, समय-सीमा पार भएमा `Elapsed` सूचित हुन्छ; `interval` ले `Interval` फर्काउँछ, `tick` ले अवधि अनुसार अघि बढ्छ र जम्मा भएका टिकहरू छोड्छ। `Deadline` ले `Instant` (मात्र `std`) वा न्यानोसेकेन्ड रिक्लिङ स्वीकार गर्छ। `TimerSlot` नवीकरणयोग्य टाइमर-स्लट हो जसलाई स्थानीय रूपमा बारम्बार `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` र `poll_elapsed` गरिन्छ; समान समय-सीमातिर पुनः-सेट गर्दा खाली-कार्य हुन्छ।

`now_ns`, `now_ms`, `try_now_ns` र `try_now_ms` ले चालु प्रवेश-सन्दर्भको एकरूप घडी पढ्छन्; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` र `try_set_wall_clock_us` (मात्र `std`) ले देरानि कलिक्रमण गरिएको Unix दीवार-घडी पढ्छन् र लेख्छन्।

`register_reclaim`, `try_register_reclaim` र `unregister_reclaim` ले प्रवेश-सन्दर्भको १ हर्ट्ज पुनर्प्राप्ति हुक प्रबन्धन गर्छन्, अवधि `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ले एक पटकको अघिबढाइमा प्रेरित नोडहरूको संख्या र सञ्चालित हुकहरूको संख्या जनाउँछ। `ReclaimId` ले स्वामी सन्दर्भ र पीढ़ी-चिन्हित स्लट-कुंजी लेख्छ, र `!Send` हुन्छ; `ReclaimSlot` ले होस्ट संरचनामा RAII मार्फत एकैकारण पंजीकरण र विनाश-समय रद्दीकरण प्रबन्धन गर्छ। `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` र `WakeHookId` ले कर्नेल ब्लकिङबाट फर्केपछि तुरुन्तै सञ्चालन हुने कम-महिमक प्रतिक्रिया-आह्वान प्रबन्धन गर्छन्।

`WeakReclaim<T>` ले `Rc<T>` लाई दुर्बल संदर्भमा घटाएर दर्ता गर्छ, पुनर्प्राप्ति ठोकाको चलनले स्वामीको आयु बढाउँदैन: प्रत्येक ठोकामा मात्र एकपटक अपग्रेड प्रयास गरिन्छ, स्वामी पहिले नै रिहा भइसकेको अवस्थामा यो खाली क्रिया हुन्छ, `is_alive` र `has_reclaim` दुवै `false` फर्काउँछन्, शून्य-चक्रले यसको आधारमा अनन्तकालसम्म अवकान्ति गर्छ।`new` ले स्वामीलाई आवरण गर्छ, `is_alive` ले प्रत्यक्ष रूपमा सजीवता जाँच गर्छ।

घडी `u64::MAX` सम्म अघि बढेपछि अर्को टिक हुँदैन: पुनर्प्राप्ति समय-सीमा पूछपध `None` फर्काउँछ, प्रेरण पनि समय-सीमाविहीन मानिन्छ, चक्र शून्य-अतिचारमा घुम्दैन, हुकहरू पनि हरेक चक्रमा पुनः सञ्चालन हुँदैनन्।

### ब्लकिङ पुल

blocking pool entirely `std` feature मा छ। `BlockingPool` ले first `spawn` मा मात्र पहिलो worker thread create गर्छ, `idle_timeout` cross गर्दा thread आफैँ exit गर्छ।

- `new(cfg)`、`with_wake(cfg, wake)`：संयोजना अनुसार पूल सिर्जना गर्छ, पछिल्लोले चक्र-जागर्ने स्रोत संलग्न राख्छ।
- `spawn`: क्लोजर सबमिट गरेर `BlockingHandle<R>` रिटर्न गर्छ।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: काउन्ट हेर्ने वा पुल बन्द गर्ने।
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: पूर्वव्यावस्थित सीमा `DEFAULT_MAX_THREAD`, पूर्वव्यावस्थित सुस्त `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` हो प्रत्येक काम-नलीले आफ्नो पहिलो कार्यअघि एकपटक मात्र सञ्चालन गर्ने हुक, पूर्वव्यावस्थित निष्क्रिय, प्ल्याटफर्मले यसले ऊर्जा-कुशल कोर बाण्डिङ वा पृष्ठभूमि QoS सेट गर्न सक्छ।
- `BlockingHandle` ले `Future<Output = io::Result<R>>` इम्प्लिमेन्ट गर्छ, `is_finished`, `cancel` र `abort` प्रदान गर्छ; ह्यान्डल ड्रप गर्दा टास्क कान्सल हुन्छ।
- `spawn_blocking`, `try_spawn_blocking` र `worker_stack_byte`: चालु प्रवेश-सन्दर्भमा क्लोजर पेस गर्छ, वा काम-नली स्ट्याक न्यूनतम गणना गर्छ (कम्तीमा ८ MiB, `RUST_MIN_STACK` मान्छ)।

### क्रस-कोर वेकिङ र त्रुटि

- `WakeDrainQueue` र `WakeReturn`: `WakeDrainQueue` हो स्वामी नली तिरको टिकट इनबक्स, `set_remote_wake` ले चक्र जागृत स्रोत स्थापना गर्छ; `WakeReturn` हो दूरस्थ नलीलाई दिने उत्पादक संरंध्य। कोर-पार टिकटहरू सिधै कार्य-रिकार्डको इनबक्स सूचकमा पुग्छन्, कुनै पंजिकामार्फत होइन र ताल पनि हुँदैन; इनबक्स पीढ़ी अनुसार पुनः-उपयोग हुन्छ, पीढ़ी मेल नखाने टिकटहरू पठाउने पक्षमा तत्काल फर्काइन्छ, सन्दर्भ विनास हुँदा प्रक्रिया-भित्र पुनर्-उपयोग-पूलमा फर्कन्छ।
- `CoreState` र `TaskWakeRef`: `CoreState` ले नली-पार सुप्त किनारा-दरवाजा प्रबन्धन गर्छ, `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` र `CORE_PENDING` चार अवस्था-नियतसंख्या निर्यात गर्छ; `TaskWakeRef` हो ८-बाइट शून्य-परमाणु सिधा जागृत संरंध्य, स्वामी नलीमा निर्माण, जागृत र मोक्क सबै शून्य-परमाणु हुन्।
- `UiWakeBridge`: प्ल्याटफर्म `UiWakeAdapter` केन्द्रित नली-पार जागृत संकेतहरू मिलाउँछ, `new`, `adapter`, `is_armed` र `rearm_latch` प्रदान गर्छ।
- `BareCoreTlsSlot` र `register_bare_tls_hook`: मात्र `not(feature = "std")` तहत उपलब्ध, कच्चा-यन्त्र प्ल्याटफर्ममा प्रत्येक-कोर स्थिर स्लट र पुनः-आह्वान प्रकाशित गर्न प्रयोग हुन्छ।
- `ExecError`：कार्य रद्द हुने, कार्य प्यानिक हुने, एक्जिक्युटर अभाव र एक्जिक्युटर बन्द भएको अवस्था छुट्याउँछ; `std` अन्तर्गत `std::io::Error` मा र निर्मूल मेसिनमा `hio_trait::IoError` मा रूपान्तरण गरिन्छ, साथै विशिष्ट कारणलाई मूल सिस्टम कोड फिल्डमा सङ्केतित गरिन्छ, जसले गर्दा `JoinResultExt` ले अझै पनि रद्द र प्यानिक छुट्याउन सक्छ। `TaskWakeRef` ले 8 बाइटको शून्य-एटोमिक ह्यान्डल कायम राख्छ, `TaskHdr` ले 56 बाइट कायम राख्छ, र दुवैलाई कम्पाइल-टाइम `assert_size!` ले निश्चित गर्छ।

## प्रदर्शन मूल्यांकन विवरण

${ ./bench/detail.md }
