# hio_exec

hio single-core scheduling kernel။ OS thread တစ်လမ်းက execution core တစ်ခုကို အတိုက်အစုံ သိမ်း၊ task၊ ready queue၊ timer wheel၊ blocking pool အားလုံး ထို thread ၏ပိုင်ဖြစ်သည်။ Scheduling hot path တွင် lock မသုံး၊ atomic instruction မထုတ်။

ထို kernel သည် upper layer မှာ အရာ ၃ မျိုး ပေးသည် — task ကို ဖန်တီး၍ wake လုပ်ခြင်း၊ deadline အလိုက် task ကို wake လုပ်ခြင်း၊ blocking call ကို core-အပြင် thread မှာ handoff လုပ်ခြင်း။ Completion event များသည် caller ၏ driver မှ ဖြေရှင်းပေးသောကြောင့် ထို kernel တစ်ခုတည်းသည် real platform driver ပေါ်တွင် ရှိ၍ pure-memory deterministic test backend ပေါ်တွင်လည်း လည်ပတ်နိုင်သည်။

## စွမ်းဆောင်ရည် အကဲဖြတ်ခြင်း

${ ./bench.md }

## အဓိက လက္ခဏာများ

- Biased reference counting — 56-byte task header သည် owner thread တွင် plain counting သုံးပြီး cross-core clone လုပ်ထားသော waker များသာ remote counting မှတစ်ဆင့် ဖြတ်သွားသည်။ Local wake၊ clone နှင့် release တွင် ပုံမှန် read/write ပဲ ဖြစ်သည်။
- Paged task slab: 128–2048 byte size class ၅မျိုးကို 16-byte align ဖြင့် 16 KiB page မှ ခြုံဖြတ်၊ core တစ်ခုစီက free block ကို cache၊ spawn နှင့် completion hot path တွင် atomic instruction မထုတ်၊ address ကို task lifetime တစ်လျှောက် မပြောင်း၊ page တစ်ခု၏ block အားလုံး ပြန်သွင်းလျှင် page ကို global allocator သို့ တိုက်ရိုက် ပြန်သွင်း၊ 1 Hz tick တစ်ခု မှတ်မသုံးရသည့် size class ကို cache block များကို page သို့ ပြန်လွှင့်၊ idle core သည် memory ကို မကြာစဉ် မဖမ်း，alignment requirement က 16 byte ထက်ကျော်သည့် future သည် independent heap allocation သို့ fallback။
- Zero-atomic root wake: `block_on` root future ၏ waker သည် refcount နှင့် wake bit ကို owner thread ၏ plain cell ထဲတွင် ထား၊ local wake၊ clone၊ drop တို့တွင် atomic instruction မထုတ်၊ သက်သက်မက်ခြင်းသာ အခြား thread သို့ clone လုပ်သည့် waker တွင်းက strong ref သို့ ယွင်း၊ atomic field ဖြင့် loop ကို ဖိတ်၊ cross-core wake ကို lock-free hook slot တစ်ခုမှ ထုတ်၊ မြည်တစ်ခုစီအတွက် lock မတပ်၊ shutdown signal ရာတွင် in-flight cross-core signal များ ထွက်သွားသည်အထိ စောင့်，ကျန်သေးသည့် local ref များကို strong ref count သို့ ယွင်း，နောက်မှရသည့် waker ကို နောက်ဆုံး release လုပ်သည့် thread က reclaim။
- Single-entry loop: Executor တစ်ခတ်တွင် context entry တစ်ကြိမ်သာ၊ wake ticket၊ time advancement၊ task driving တို့ အားလုံး entry state တစ်ခုတည်းကို reuse၊ timer မရှိသည့် ခတ်တွင် 64 round tick ဖြင့် clock ကို lazy sample လုပ်ပြီး reclaim，idle သို့မဟုတ် purely local loop တွင် ခတ်တစ်ခုချီ clock မကောက်။
- Remote-wake-driven adaptive spin: မြစ်ပြင်မှ ticket တကယ်ပြန်လာသည့်အခါ သို့မဟုတ် root future က remote wake ကို မြင်ရသည့်အခါသာ park budget ကို `SHORT_SPIN_CNT` သို့ reset၊ spin တစ်ကြိမ်လျှင် work မရလျှင် ကြိမ်ဝက်သက်，pure single-core I/O loop သည် kernel wait အလိုမတိုင်မီ spin သုည，remote producer burst ကောက်သည့်အခါ နောက်တစ်ခါ wake ကို ချက်ချင်း ကိုက်နိုင်။
- Task မှာ reference မဆွဲ: core context မှ spawn လုပ်သည့် task များသည် context ID၊ inbox pointer၊ generation တို့သာ record，creation နှင့် release တစ်ခုစီအတွက် refcount operation တစ်ကြိမ် လျော့，cross-core ticket သည် inbox ထဲ တိုက်ရိုက် ကျ၊ global registry ကို scan မထပ်，inbox ကို generation ဖြင့် reuse，ပျက်သည့် ticket ကို sender ကို ပြန်，နောက်မှရသည့် waker သည် နှာသည့် context မှာ မရေး။
- Zero-allocation ready queue — 2 KB fixed ring သည် L1 cache တွင် နေမဖြစ်စေ တင်ထားပြီး most-recent wake slot တစ်ခုနှင့် task header field များကို ပြန်သုံးသော intrusive overflow list တစ်ခု ပါဝင်သည်။ Peak က ကျော်သွားပြီးနောက် queue သည် fixed footprint သို့ ပြန်သွားသည်။
- အချိန်ကိန်းသေအချိန်တိုင်းခြင်း: လေးအဆင့် 64 slot bitmap timer wheel သည် စုစုပေါင်း 4 KB နေရာယူသည်။ နောက် deadline ကို bitmap rotation နှင့် trailing-zero count ဖြင့် တစ်ကြိမ်တည်းတွက်ယူပြီး၊ empty slot အားလုံးကို ဖြတ်သန်းသည်။ ထို့အပြင် နေရာတိုင်းတွင် ပြန်တပ်ဆင်နိုင်ပြီး cancel လုပ်နိုင်သော သီးခြား `TimerSlot` ကိုလည်း ပံ့ပိုးပေးသည်။ `with_tick_ns` ဖြင့် tick ကို 250 µs သို့မဟုတ် 500 µs သို့ ပြောင်းနိုင်သည်။ လေးအဆင့် 64 slot layout နှင့် 4 KB footprint များ မပြောင်းလဲဘဲ၊ တစ်ခါလှည့်လည်ရုံဖြင့် ဖော်ပြနိုင်သော အကြီးဆုံးကာလသည် tick တိုသွားလျှင် တိုသွားသည်။ Sub-tick deadline များသည် တိကျသော nanosecond fast path ကို သုံးသည်။ မရောက်သေးလျှင် linked list ကို မရွှေ့ဘဲ ထားရှိသည်။ Cascade ကြားတွင် deadline ရောက်ပြီးသော list အားလုံးကို batch ဖြင့် ပြန်ဖြန့်ဝေပြီး၊ slot တစ်ခုတည်းအတွင်း FIFO ကို ထိန်းသိမ်းသည်။ Batch cancel သည် လက်ရှိအနည်းဆုံးတန်ဖိုးကို ဖယ်ရှားပြီးနောက် တစ်ကြိမ်တည်း ပြန်တွက်ချက်ပြီး၊ တစ်ခုချင်းစီ ပြန်စစ်ရန် မလိုအပ်တော့ပေ။
- အလိုအလျောက် wall clock နှင့် နိုးထပြီးနောက် hook: `now_ns` / `now_ms` သည် တစ်ခါလည်လည်သီအဲဥ်တာက ကက်ရှ်ထားသော monotonic clock ကို ဖတ်ရှုသည်။ `wall_clock_us` / `wall_clock_ms` သည် lazy calibration ဖြင့် မကြာခဏ ဖြစ်သော `clock_gettime` system call များကို ရှောင်ရှားသည်။ `register_wake_hook` ဖြင့် connection pool သို့မဟုတ် state machine များသည် generation အလိုက် kernel wake ပြန်လာပြီးနောက် overhead နည်းသော callback များကို မှတ်ပုံတင်ခွင့် ရရှိသည်။
- အလေးချိန်ပေးထားသော အုပ်စုခွဲခြားစီမံမှု: ကူညီစီမံမှုအုပ်စုများသည် အနည်းဆုံး scaled virtual runtime အရ အကောင်းဆုံးကို ရွေးချယ်သည်။ Quota ခြင်းအသက်အား ကြိုတင်တွက်ထားသော fixed-point reciprocal များဖြင့် အစားထိုးထားသဖြင့် မြှောက်ခြင်းနှင့် ပေါင်းခြင်းတစ်ကြိမ်၊ right shift တစ်ကြိမ်ဖြင့် ကုန်ကျစရိတ်တွက်နိုင်ပြီး၊ integer division မလုပ်တော့ပေ။ ပတ်စဉ် poll တစ်ခုစီတွင် wall clock ကွာဟချက်အရ ကုန်ကျစရိတ်တွက်ပြီး၊ တစ်ကြိမ်တွက်ချက်မှု၏ အထက်ကန့်သတ်ချက်အဖြစ် cooperative slice ကို အသုံးပြုသည်။ Core thread ကို OS က preempt ချသော အချိန်ကို preempt ခံရသော အုပ်စုတွင် မမှတ်တမ်းတင်ပါ။ Poll အတွင်း တကယ့် block ဖြစ်နေလျှင်လည်း slice တစ်ခုတည်းသာ မှတ်တမ်းတင်သည်။ ဘာကြောင့်ဆိုသော် core တစ်ခုလုံးကို တစ်ဦးတည်း သုံးနေပြီး၊ blocking task သည် blocking pool သို့ ပေးအပ်သင့်သောကြောင့် ဖြစ်သည်။ ကူညီအုပ်စုကို လုံးဝမသုံးဖူးသော core များသည် idle reset ကို လုံးဝ ဖြတ်သန်းသည်။
- Idle memory reclaim: 1 Hz reclaim hook သည် loop နှင့်အတူ ရွေ့，slab table၊ buffer pool သို့မဟုတ် driver သည် သီတင်းသုံးသော physical memory ကို ပြန်၊dedicated timer task မလို，hook များသည် generation ပါသည့် dense slot table ထဲတွင် သိမ်း，deregister နှင့် liveness check တို့ constant time，tick snapshot သည် buffer တစ်ခုတည်း reuse，steady state တွင် allocation မထပ်，task slab ၏ idle size class များလည်း tick နှင့် ချိတ်，cache block လုံးဝရှိမှသာ next reclaim time ကို park ceiling ထဲ ထည့်။
- Lazy blocking pool: blocking task ပထမအကြိမ်က worker thread ကို ဖန်တီး，idle timeout ပြီးလျှင် thread ကိုယ်ပိုင် exit，blocking capability မသုံးသည့် core များတွင် thread မကျန်，result သည် lock-free single-value channel ဖြင့် ပြန်，waiter များ poll လုပ်သည့်အခါ lock မတပ်，cancel နှင့် pool shutdown တို့သည် explicit error သို့ ယွင်း။
- Ordered shutdown — Executor သည် အရင်ဆုံး root wake ကို close လုပ်ပြီး active tasks များကို cancel၊ timer wheel ကို clear၊ worker threads များကို join၊ နောက်ဆုံးမှ driver ကို release လုပ်သည်။ Late-coming wake များသည် already-closed signal ထဲသာ hit လုပ်မည်ဖြစ်သည်။
- `no_std` + `alloc` dual track: default `std` feature သည် system clock၊ blocking thread pool၊ standard library error conversion ကို ပေး，default features ကို ဖွင့်လိုက်သည့်အခါ scheduling kernel၊ timer wheel၊ ticket inbox အားလုံး compile，local state ကို unified slot interface ဖြင့် သိမ်း，bare-metal platform တွင် `register_bare_tls_hook` ဖြင့် "current core ID + per-core slot pointer" callback ကို register，register မလုပ်လျှင် core 0 ၏ built-in static slot သို့ fallback။

## File Layout

- `src/lib.rs`: package အဆင့် အကျဉ်းချုပ်နှင့် public interface export များ။
- `src/task/`: task header၊ biased reference count၊ state machine နှင့် raw task handle များ။
- `src/slab.rs`: core တစ်ခုစီအတွက် size-class task slot cache၊ 16 KiB page slice ခွဲဝေမှုနှင့် page အဆင့် reclaim။
- `src/tls.rs`: core-local state unified slot၊ host thread-local နှင့် bare-metal slot callback များ။
- `src/cold_mutex.rs`: cold-path mutex: host `Mutex` သို့မဟုတ် bare-metal single-byte spinlock။
- `src/portable.rs`: panic convergence၊ reference count overflow termination နှင့် yield fallback။
- `src/waker.rs`: dual-path wake table၊ borrowed waker နှင့် cross-core ticket inbox များ။
- `src/queue/`: ready ring၊ overflow linked list၊ cooperative budget နှင့် core context များ။
- `src/timer/`: timer wheel၊ sleep နှင့် timeout primitive များ၊ periodic timer နှင့် reclaim hook များ။
- `src/blocking.rs`: လိုအပ်သည့်အခါ ဖန်တီးပြီး idle ဖြစ်သည့်အခါ exit လုပ်သော blocking thread pool (`std` သာ)။
- `src/exec/`: executor loop၊ system clock နှင့် shutdown sequence။
- `src/join.rs`: task join handle နှင့် result extension များ။
- `src/comb.rs`: zero-allocation `join`၊ `try_join`၊ `select` နှင့် `Either` များ။
- `src/error.rs`: task failure reason များ။
- `examples/exec_loop.rs`: အပြည့်အစုံ demo: task spawn၊ yield၊ timer၊ blocking နှင့် shutdown အခါ cleanup။

## အသုံးပြုမှုနှင့် အင်တာဖေ့စ်

```rust
//! Deterministic mock backend ပေါ်တွင် `Executor` တစ်ခုကို drive: task spawn၊
//! cooperative yield၊ sleep၊ interval၊ timeout စောင့်，blocking closure
//! တစ်ခုကို offload၊ 1 Hz reclaim hook တပ်၊executor drop မှာ
//! background task က cancel ဖြစ်ကြောင်း ပြသသည်။

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Reclaim tick ကို လက်ခံရရှိသည့် ကြိမ်ရေ ကို သွင်းတွဲ။
struct TickHook {
  /// လက်ခံရရှိသည့် tick ကြိမ်ရေ။
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// သူ့ကို ပိုင်ဆိုင်သည့် future ကို drop လုပ်လျှင် flag တစ်ခုကို set လုပ်။
struct DropProbe {
  /// Main thread နှင့် share လုပ်သည့် flag။
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ပြသရန် collect လုပ်သည့် value။
struct Summary {
  /// Spawn လုပ်သည့် task ၏ output၊`JoinResultExt` ဖြင့် ဖတ်။
  joined: u32,
  /// Free entry မှ spawn လုပ်သည့် task ၏ output။
  nested: u32,
  /// Offload လုပ်သည့် blocking closure ၏ output။
  offloaded: u32,
  /// Root future ၏ sleep တစ်လျှောက် reclaim tick ကို လက်ခံရရှိသည့် ကြိမ်ရေ။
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
    // Spawn လုပ်သည့် task သည် value ထုတ်မီ yield သုံးကြိမ်။
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry သည် မိမိ thread ၏ entry context ကို ညွှန်း။
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blocking closure သည် core အပြင်တွင် run，loop ဖြင့် result ပြန်။
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Cycle တစ်ခုလျှင် tick တစ်ခု，4 KB timer wheel တစ်ခုတည်းမှ ပေး။
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inner sleep သည် deadline ကို ဝန်မပြေး，race အရ ဦးစန့် timeout ဖြစ်။
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Cancel လုပ်သည့် task သည် value မဟုတ်ဘဲ cancellation ကို report။
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Mock clock က interval တစ်ခုတက်သည့်အခါ၊1 Hz hook ကို trigger။
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Background task သည် ဤနေရာတွင် park，executor ကို drop လျှင် cancel။
    // Probe သည် future ဖြင့် capture၊poll မလုပ်သည့် task ကိုလည်း drop။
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

Full demo မှာ `examples/exec_loop.rs` တွင်ရှိပြီး deterministic test backend ပေါ်တွင် လည်ပတ်သည်။

## Interface

### Executor

`Executor<D, C = SystemClock>` သည် `ExecutorWithClock<D, C>` ၏ `std` အောက်ရှိ အမည်တူအစားထိုး (alias) ဖြစ်ပြီး၊ ကာနယ် ကွန်တက်စ်တစ်ခုနှင့် ဒရိုက်ဗာတစ်ခုကို ပေါင်းစည်းထားသည်။ ဘာမဲ့စက်တွင် စနစ်နာရီမရှိသောကြောင့် `Executor<D, C>` တွင် နာရီအမျိုးအစားကို အတိအလင်း ပေးရမည်။ ဂျင်နရစ်စထရပ်ခ်ျချာ တစ်ခုတည်းက တည်ဆောက်မှုနှစ်မျိုးစလုံးကို တစ်ပြိုင်နက် ထမ်းဆောင်ပြီး၊ လှည့်ပတ်မှုနှင့် ပိတ်သိမ်းသည့်အစီအစဉ်ကို တစ်ကြိမ်သာ ရေးသားသည်။

- `new`၊`with_driver_clock`၊`with_clock`: သက်သက် system clock၊driver ၏ clock သို့မဟုတ် အခြား clock ဖြင့် construct；`new` သည် `std` အောက်တွင်သာ သုံး။
- `driver`၊ `ctx`၊ `local_wake`၊ `enter` — driver၊ core context၊ loop wake handle ကို retrieve လုပ်ခြင်း သို့မဟုတ် context သို့ enter လုပ်ခြင်း။
- `spawn`၊`spawn_blocking`၊`set_blocking_cfg`: task spawn၊blocking closure submit၊pool ဖန်တီးမီ configuration set；နောက် နှစ်ခုသည် `std` အောက်တွင်သာရှိ။
- `set_poll_budget`၊`poll_budget`: poll budget install သို့မဟုတ် ဖတ်；`PollBudget` သည် cooperative task budget နှင့် user-space busy-poll budget ခွဲ၊`from_mode` သည် `PollMode::BusyPoll` ကို 50 µs မတက်သည့် spin window သို့ map，အခြား wait strategy များသည် interrupt budget ကို မျှ။
- `register_reclaim`၊ `unregister_reclaim` — 1 Hz reclaim hook များ add/remove လုပ်သည်။
- `block_on`: root future ကို drive။ခတ်တစ်ခုစီတွင် cross-core ticket အားလုံး clear，timer wheel နှင့် reclaim tick အပြင်，cooperative budget တစ်ခတ် run；single-core fast path သည် local queue၊pending ticket သို့မဟုတ် root wake တွင် work ရှိလျှင် နောက်ခတ် သို့ တိုက်ရိုက်၊သုံးခုလုံး သုညမှသာ wait。Timer မရှိ၊driver ၏ `has_dirty_reclaim()` false ဖြစ်လျှင် `None` ပေးပြီး infinite block，အခြားတွင် nearest deadline ဖြင့် bounded wait。Local empty queue check သည် length count ကိုသာဖတ်，ready ring ကို scan မထပ်。Timer wheel က deadline မရှိ၊reclaim hook မရှိ၊driver မမစ်သည့် ခတ်တွင် clock မဖတ်，reading သည် နောက်ဆုံး advance ပွဲမှ မပြောင်း，နောက်မှ mount လုပ်သည့် relative deadline နှင့် periodic tick သည် clock ဖြင့် reading ကို ပြန်ရယ်ပြီး absolute time သို့ parse။မိမိ driver ဖြင့်သော future အတွင်း re-enter လျှင် error။
- `Clock` နှင့် `LocalSpawn` ကို implement လုပ်သည်။ Drop ၌ fixed order အရ signal close၊ task cancel၊ worker thread join၊ driver release တို့ကို ပြီးဆုံးစေသည်။

`SystemClock` သည် `Instant` ကို origin၊reading သည် monotonic nanosecond，system suspend time ကို ဖယ်၊`std` အောက်တွင်သာပေး။Bare-metal တွင် caller သည် `with_clock` ဖြင့် ကိုယ်ပိုင် `Clock` ကို pass။

### ကာနယ် ကွန်တက်စ်နှင့် တာစ့်ခ်များ

`CoreContext` သည် ready queue၊ active task table၊ timer wheel၊ cross-core ticket inbox နှင့် blocking pool များကို hold လုပ်သည်။

- `new`၊ `with_now_ns` — zero ဖြစ်ပုံမှ၊ given reading ဖြစ်ပုံမှ create လုပ်နိုင်သည်။
- `enter` — guard drop ဖြစ်သည့်အထိ context သို့ enter။ `spawn` မှ task spawn။
- `drive_budget`၊ `drive_until_idle`၊ `drain_remote` — cooperative budget တစ်ကြိမ် execute၊ idle အထိ drive၊ remote ticket များသာ process။
- `advance_time`၊`now_ns`၊`next_deadline_ns`၊`next_wakeup_ns`၊`set_clock_anchor`: timeline ကို advance နှင့် query；`next_deadline_ns` သည် mount၊cancel၊advance အခါတိုင်း ပြန်ရယ်သည့် cache ကို ဖတ်，query ၏ တွင်း timer wheel ကို မဖြင့်။
- `next_slab_reclaim_ns`: task slab idle reclaim ၏ next 1 Hz tick，cache block ရှိမှသာ return။
- `register_reclaim`၊ `unregister_reclaim`၊ `set_remote_wake`၊ `has_active`၊ `has_queued`၊ `wake_sink`၊ `shutdown_active`; `set_clock_anchor`၊ `set_blocking_cfg`၊ `spawn_blocking`၊ `blocking_worker_cnt`၊ `has_blocking_pool` တို့သည် `std` အောက်တွင်သာ ရှိသည်။

Ready queue ကို `CoreContext::drive_budget` နှင့် `has_queued` တို့က မောင်းနှင်ပေးသည်။ `ReadyQueue`၊ `push_fifo`၊ `push_lifo`၊ `pop` နှင့် `clear` တို့သည် crate အတွင်းရှိ ဖွဲ့စည်းပုံဆိုင်ရာ အသေးစိတ်အချက်အလက်များဖြစ်သည်။ `drive_budget` သည် `DriveStat { polled, has_more }` ကို ပြန်ပေးသည်။ `COOP_BUDGET` သည် ပြင်ပထုတ်ထားသော ပူးပေါင်းမှုဘတ်ဂျက်ဖြစ်သည်။ စက်ဝိုင်းပုံစံစွမ်းဆောင်ရည်၊ LIFO ဆက်တိုက်ဆွဲယူမှုအမြင့်ဆုံးကန့်သတ်ချက်နှင့် ပုံသေပုံစံတို့အားလုံးသည် crate အတွင်းရှိ ဖွဲ့စည်းပုံဆိုင်ရာ ကိန်းသေများဖြစ်ပြီး ပြင်ပမှ အမည်ပေးထားခြင်းမရှိပါ။

`spawn_local` နှင့် `try_spawn_local` သည် မိမိ entry context မှ task spawn၊`yield_now` သည် yield တစ်ကြိမ်၊reschedule ကို FIFO end သို့ပေး။`RawTask` သည် task-level scheduling၊cancel၊wake နှင့် join ကို ပေး၊`TaskSched` သည် task ၏ scheduler contract၊`TaskHdr` သည် fixed 56-byte task header၊`current_owner_id` သည် မိမိ thread ၏ owner ID ကို ပြန်။

`JoinHandle<T>` ကို စောင့်သည့် join task သည် completion notification ဖြင့် FIFO end သို့ dispatch၊recent wake slot မဟုတ်：just-completed task ၏ peers သည် သာမန် တစ်ခတ်တွင် နား，joiner ကို ဦးစစီ run လျှင် ပြန် block။`JoinHandle<T>` သည် `Future<Output = ExecResult<T>>` implement၊`std` အောက်တွင် alias သည် `io::Result<T>`，bare-metal အောက်တွင် allocation-agnostic `hio_trait::IoResult<T>`；`is_finished`၊`cancel`၊`detach` နှင့် `abort` ပေး။`JoinResultExt` သည် result ပေါ်တွင် `exec_error`၊`is_cancelled`၊`is_panicked` နှင့် `unwrap_or_cancel` ပေး，cancel နှင့် panic ကို ခွဲခြားနိုင်။

### Timers

`TimerWheel` သည် အဆင့်လေးဆင့်ရှိသော bitmap အချိန်စက်ဝိုင်းဖြစ်ပြီး `new`၊ `with_tick_ns`၊ `arm`၊ `disarm`၊ `advance_into`၊ `clear` နှင့် `next_deadline_ns` တို့က ချိတ်ဆက်ခြင်း၊ ပယ်ဖျက်ခြင်း၊ ရှေ့ဆက်ခြင်းနှင့် စစ်ဆေးမေးမြန်းခြင်းတို့ကို ဖုံးကွယ်ထားသည်။ `SLOT_CNT` နှင့် `WHEEL_SPAN` တို့သည် crate အတွင်းရှိ ဖွဲ့စည်းပုံဆိုင်ရာ ကိန်းသေများဖြစ်ပြီး `NS_PER_TICK` သည် ပြင်ပထုတ်ထားသော ပုံမှန်တစ်ချက်ချိန်ဖြစ်သည်။ `NS_PER_TICK_NZ` သည် တစ်ချက်ချိန်ဆော့ခ်ကို ဖန်တီးရာတွင် အသုံးပြုသည့် ၎င်း၏ `NonZeroU64` ပုံစံဖြစ်သည်။ `tick_ns` နှင့် `span_ns` တို့က လည်ပတ်နေစဉ်တစ်ချက်ချိန်နှင့် ဖော်ပြနိုင်သည့် အကြာဆုံးကြာချိန်တို့ကို အစီရင်ခံသည်။ `WHEEL_SPAN` သည် အမြဲတမ်း တစ်ချက်ချိန်အရေအတွက်ဖြင့် (2²⁴ ခု) တွက်ချက်ထားသဖြင့် `span_ns = WHEEL_SPAN × tick_ns` ဖြစ်သည်။ ပုံမှန်အားဖြင့် 1 ms သည် နာရီ 4.7 ခန့်၊ 250 µs သည် မိနစ် 70 ခန့်နှင့် 125 µs သည် မိနစ် 35 ခန့်ဖြစ်သည်။

`sleep` နှင့် `sleep_until` သည် embedded `TimerNode` ပါသော `Sleep` ကို ပြန်，allocation မထပ်，node သည် ပထမ poll တွင် in-place init，ထို့ကြောင့် inner future ready ဖြစ်ပြီး မကောက်သည့် `Timeout` သည် deadline description ကိုသာရေး၊node မ build၊`node` သည် ပထမ poll မတိုင်ခင် `None` ပြန်။`timeout` နှင့် `timeout_at` သည် `Timeout<F>` ပြန်，timeout သည် `Elapsed` report；`interval` သည် `Interval` ပြန်၊`tick` သည် period ဖြင့် advance၊pending ticks ကို skip။`Deadline` သည် `Instant`（`std` သက်သက်）သို့မဟုတ် nanosecond reading ကို ခံ။

`register_reclaim`၊ `try_register_reclaim` နှင့် `unregister_reclaim` တို့သည် context အတွင်းသို့ ဝင်ရောက်သော 1 Hz ပြန်လည်ယူဆောင်မှု hook များကို စီမံပေးပြီး ၎င်းတို့၏ကာလသည် `RECLAIM_INTERVAL_NS` ဖြစ်သည်။ `TimerStat { fired, reclaimed }` သည် တစ်ကြိမ်ရှေ့ဆက်စဉ် လှုံ့ဆော်ခံရသော node အရေအတွက်နှင့် အကောင်အထည်ဖော်ခဲ့သော hook အရေအတွက်တို့ကို အစီရင်ခံသည်။ မှတ်ပုံတင်ခြင်းသည် ခေါ်ဆိုသည့်အချိန်တွင် ဝင်ရောက်နေသော context သို့မဟုတ် `Executor`/`CoreContext` ဟု အမည်ပေးထားသော context တွင် ဖြစ်ပေါ်ပြီး ပြန်ပေးထားသော `ReclaimId` သည် ၎င်း၏ပိုင်ရှင် context နှင့် generation ပါဝင်သည့် slot key ကို မှတ်တမ်းတင်ထားကာ `!Send` ဖြစ်သည်။ မှတ်ပုံတင်ဖျက်သိမ်းခြင်းတွင် ပိုင်ရှင်ကိုသာ စစ်ဆေးပြီး လက်ရှိဝင်ရောက်နေသော context မည်သည့်အကြောင်းမျှ မသက်ဆိုင်ပေ။ ပိုင်ရှင်ကို ဖျက်သိမ်းပြီးနောက် `false` ကို ပြန်ပေးသည်။

`WeakReclaim<T>` သည် `Rc<T>` ကို weak reference အဖြစ် လျှော့ချပြီး register လုပ်သည်။ reclaim beat သည် owner ၏ lifetime ကို တိုးမည် မဟုတ်ပါ။ beat တိုင်းတွင် upgrade ကြိုးစားတာ တစ်ကြိမ်သာ ဖြစ်ပြီး၊ owner က free သွားပါက no-op ဖြစ်သွားသည်။ `is_alive` နှင့် `has_reclaim` နှစ်ခုလုံး `false` ပြန်သည်။ idle loop သည် ဤအခြေအနေအရ အကန့်အသတ်မရှိ နားနေသည်။ `new` သည် owner ကို wrap လုပ်ပြီး၊ `is_alive` သည် တိုက်ရိုက် alive check လုပ်သည်။

### Blocking Pool

Blocking pool သည် အားလုံး `std` feature အောက်တွင်ရှိ။`BlockingPool` သည် ပထမ `spawn` တွင် worker thread ပထမလုံးကို ဖန်တီး，`idle_timeout` ကျော်သည့် thread သည် ကိုယ်ပိုင် exit။

- `new(cfg)`၊ `with_wake(cfg, wake)` - config အရ pool ကို create လုပ်သည်။ နောက်ပါ function သည် loop wake source ကို ထည့်သွင်းပေးသည်။
- `spawn` — closure submit လုပ်ပြီး `BlockingHandle<R>` ပြန်ပေးသည်။
- `worker_cnt`၊ `idle_cnt`၊ `pending_cnt`၊ `shutdown` — count များကို observe သို့မဟုတ် pool ကို close လုပ်သည်။
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：default cap `DEFAULT_MAX_THREAD`，default idle `DEFAULT_IDLE_TIMEOUT`；`worker_init` သည် worker thread တစ်ခုစီ ပထမ task မတိုင်ခင် တစ်ကြိမ်သင့် hook，default no-op،platform သည် energy-efficient core binding သို့မဟုတ် background QoS ကို set။
- `BlockingHandle` သည် `Future<Output = io::Result<R>>` ကို implement လုပ်ပြီး `is_finished`၊ `cancel` နှင့် `abort` များကို provide လုပ်သည်။ Handle ကို drop လျှင် task cancel ဖြစ်မည်။
- `spawn_blocking` နှင့် `try_spawn_blocking` — current entered context သို့ closure submit လုပ်သည်။

### ကာနယ်ဖြတ်ကျော် နှိုးဆော်မှုနှင့် အမှားများ

`WakeDrainQueue` သည် owner thread ဘက်ရှိ ticket inbox ဖြစ်သည်။ `set_remote_wake` သည် loop wake source ကို install လုပ်သည်။ `WakeReturn` သည် remote thread ထံသို့ ပေးအပ်သော producer handle ဖြစ်သည်။

ကိုယ်ခြား ticket များသည် မည်သည့်မှတ်ပုံတင်ကောင်းစွာမှ မဖြတ်သန်းဘဲ၊ lock လည်းမယူဘဲ task record ၏ inbox pointer တွင် တိုက်ရိုက်ရောက်ရှိသည်။ inbox ကို generation အလိုက် ပြန်လည်အသုံးပြုပြီး generation မကိုက်ညီသော ticket များကို မူလပို့သူထံ အတိုင်းအတူပြန်ပေးသဖြင့် နောက်ကျလာသော wake-up message များသည် context အသစ်ထဲသို့ ရေးသွင်းခြင်းမရှိပေ။ context ကို ဖျက်သိမ်းသည့်အခါ inbox သည် မှတ်ပုံတင်ဖျက်သိမ်းခြင်းမဟုတ်ဘဲ process အတွင်းရှိ ပြန်လည်အသုံးပြုရေးပူးပေါင်းကန်ထရိုင်းသို့ ပြန်သွားသည်။

`ExecError` သည် task cancel၊task panic၊executor မရှိ၊executor close တို့ကို ခွဲ，`std` အောက်တွင် `std::io::Error` သို့ convert，bare-metal အောက်တွင် `hio_trait::IoError` သို့ convert၊specific reason ကို raw syscall code field တွင် encode،`JoinResultExt` သည် cancellation နှင့် panic ကို ခွဲခြားနိုင်ဆက်။`TaskWakeRef` သည် 8-byte zero-atomic handle ကို မှီ，`TaskHdr` သည် 56 byte ကို မှီ，နှစ်ခုလုံးကို compile-time `assert_size!` ဖြင့် fix။

## စွမ်းဆောင်ရည် အကဲဖြတ်ခြင်း အသေးစိတ်

${ ./bench/detail.md }
