# hio_exec

hio-ৰ এক-কোৰ চিডুলিঙ-ৰ কোৰ্নেল। একটাকৈ OS থ্ৰেড-এ একটাকৈ এক্সিকিউচন কোৰ একক ভাৱে দখল কৰে; টাস্ক, ৰেডি কিউ, টাইমাৰ হুইল আৰু ব্লকিং পুল — সকলো সেই থ্ৰেড-ৰ। চিডুলিঙ-ৰ হট পাথত কোনো লক নাপৰে, এটোমিক ইণষ্ট্ৰাউচন-ও নাপৰে।

ই ওপৰৰ স্তৰলৈ তিনিটা জিনিস প্ৰদান কৰে: টাছক সৃষ্টি কৰি জাগোৱা, ডেডলাইন অনুসৰি টাছক জাগোৱা, আৰু ব্লকিং কলবোৰ কোৰ-বাহিৰ থ্ৰেডক বুজায়। সম্পূৰ্ণ ইভেণ্টসমূহ কলকাৰীৰ ড্ৰাইভৰে পঠিয়ায়, সেয়ে একে কোৰ্নেলটোৱে বাস্তৱ প্ল্যাটফৰ্ম ড্ৰাইভৰত আৰু চুৰা মেমৰীৰ নিৰ্দিষ্টকৰী পৰীক্ষা ব্যাকএণ্ডত দুয়োটা পৰিৱেশত চলাব পাৰে।

## প্ৰাৱণতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- বাইয়াছড ৰেফাৰেন্স কাউণ্টিং: ৫৬ বাইটৰ টাছক হেডে অনাৰ থ্ৰেডত সাধাৰণ কাউণ্ট ব্যৱহাৰ কৰে, কেৱল ক্ৰছ-কোৰ ক্ল'ণ হোৱা ৱেকাৰবোৰেই ৰিম'ট কাউণ্ট লয়; স্থানীয় জাগোৱা, ক্ল'নিং আৰু মুক্তকৰণ — সকলো সাধাৰণ পঢ়া-লিখা।
- পেজীড টাস্ক স্লট: 128–2048 বাইটৰ পাঁচটা সাইজ ক্লাছ 16-বাইট এলাইনমেন্টত 16 KiB পেজৰ পৰা কাটি উলোৱা হয়, প্ৰতি-কোৰ-স্বত্ব ফ্ৰী-ব্লক ক্যাচ থাকে; স্পন আৰু কমপ্লিট-ৰ হট পাথত এটোমিক ইণষ্ট্ৰাউচন নাপৰে, টাস্ক-ৰ প্ৰাণকাললৈ অ্যাড্ৰেছ অপৰিৱৰ্তনীয়; পোৱা পেজ-ব্লক সকলো উলিওৱা হ'লে পেজ পোনপটীয়াকৈ গ্লোবাল অ'লেচাৰলৈ ঘূৰাই দিয়া হয়, এটা 1 Hz বিট ধৰি অপ্ৰয়োগ হ'লে সাইজ ক্লাছ-ৰ ক্যাচ ব্লকবোৰো পেজলৈ ঘূৰাই দিয়া হয়, idle কোৰে দীৰ্ঘসময় মেমৰী নধৰে। 16-বাইটতকৈ বেছি এলাইনমেন্ট-আৱিষ্যক future-বোৰ পৃথক হিপ অ'লেচনলৈ ফলবাক কৰে।
- জাৰো এটোমিক ৰুট উইক: `block_on`-ৰ ৰুট future-ৰ উইকাৰে reference count আৰু wake bit মালিক থ্ৰেড-ৰ সাধাৰণ unit-ত ৰাখে; local wake, clone আৰু release-ত এটোমিক ইণষ্ট্ৰাউচন নাপৰে; আন থ্ৰেডলৈ cloned হ'লেহে strong ref-ত আপগ্ৰেড কৰি এটোমিক ফীল্ডৰ জৰিয়তে ন'টিফাই কৰা হয়। cross-core wake lock-free hook slot-ৰ জৰিয়তে প্ৰেৰণ কৰা হয়, প্ৰতিটো wake-ৰ বাবে লক নাখোৱা হয়; shutdown signal-ত পৰবে cross-core signal শেষ হ'লৈ বৈ, তাৰ পিছত বাকী local ref-বোৰ strong ref count-লৈ ৰূপান্তৰ কৰা হয়; late-arriving উইকাৰ শেষ-বছৰ থ্ৰেডে সংগ্ৰহ কৰে।
- single-entry লুপ: executor-এ প্ৰতিটো round-ত একপৰমatta context entry কৰে; wake ticket, time advance আৰু task drive — সপোনো entry state ব্যৱহাৰ কৰে; timer নথকা round-ত 64-round বিটত lazily clock reclaim কৰা হয়, idle বা pure local loop-ত প্ৰতি-round-ত clock-লৈ call নকৰা হয়।
- remote-wake-চালিত adaptive spin: প্ৰকৃত cross-core ticket reflux হ'লে বা ৰুট future-ই remote wake দেখা পালেহে park budget `SHORT_SPIN_CNT`-ত ৰিছেট হয়; প্ৰতি-স্পিনত কাৰ্য নাপালে আধা কৰা হয়। pure single-core I/O loop-ত kernel wait-ৰ আগত spin শূন্য, remote producer burst-ৰ পিছত তাৰ পিৰা next wake ধৰিব পাৰে।
- টাস্ক-ই reference নধৰে: core context-ৰ পৰা derived task-ই context number, inbox pointer আৰু generation ধৰি ৰাখে; generation আৰু release-ত প্ৰতিটো reference count-ত এটা কম; cross-core ticket পোনপটীয়াকৈ সেই inbox-লৈ যায়, global registry scan নকৰা হয়। inbox generation-ৰ পৰিৱৰ্তনত পুনৰ্ব্যৱহাৰ হয়, expired ticket sender-লৈ ঘূৰি যায়, সেয়েহে late-arriving উইকাৰ নতুন context-লৈ লিখিব নাপায়।
- জেৰ-অল'কেচ্যন ৰেডি চেডি: ২ KB স্থিৰ ৰিঙটো প্ৰথম-স্তৰৰ কেচত থাকে, ইয়াৰোপৰি এটা সাম্প্ৰতিক জাগোৱা স্ল'ট আৰু এটা টাছক হেড ফিল্ড ব্যৱহাৰ কৰি বনোৱা ইনট্ৰুছিভ 'ফাৰ লিষ্ট আছে; ঢৌৰ পিছত চেডিটো স্থিৰ স্থানলৈ ঘূৰি আহে।
- স্থিৰ-সময়ৰ টাইমাৰিঙ: চাৰি-স্তৰীয় 64-ছ্লট বিটমেপ টাইম-হুইলে মুঠ 4 KB স্থান দখল কৰে; পৰৱৰ্তী সমাপ্তি-সময় বিটমেপ ঘূৰোৱা আৰু অন্তিম শূন্য গণনাৰ জৰিয়তে এবাৰেই নিৰ্ণয় কৰা হয়, আৰু সকলো খালী ছ্লট উপেক্ষা কৰা হয়; ইয়াৰ উপৰি স্থানীয়ভাৱে পুনৰ ইনষ্টল আৰু বাতিল কৰিব পৰা স্বতন্ত্ৰ `TimerSlot`-ও প্ৰদান কৰা হয়। `with_tick_ns`-এ স্কেলটো 250 µs বা 500 µs-লৈ সলনি কৰিব পাৰে; চাৰি-স্তৰীয় 64-ছ্লট বিন্যাস আৰু 4 KB ব্যৱহাৰ অপরিবৰ্তিত থাকে, কিন্তু স্কেল সংকুচিত হোৱাৰ লগে লগে সম্পূৰ্ণ চক্ৰে প্ৰকাশ কৰিব পৰা সময়ো কমে; উপ-স্কেলৰ সমাপ্তি-সময়ে সূক্ষ্ম নেনোছেকেণ্ড পথ অনুসৰণ কৰে—সময় নোহোৱালৈকে লিংকড-লিষ্ট অপরিবৰ্তিত ৰখা হয়, আৰু স্তৰ পাৰ হৈ শৃংখলাবদ্ধ হ’লে সম্পূৰ্ণ সমাপ্ত-লিষ্টটো গোটেইকৈ পুনৰ বিতৰণ কৰা হয়; একে ছ্লটৰ ভিতৰত FIFO ব্যৱস্থা অক্ষুণ্ণ ৰখা হয়। গোটেইকৈ বাতিল কৰাৰ সময়ত কেৱল বৰ্তমানৰ ন্যূনতম মানটো আঁতৰোৱাৰ পিছত এবাৰেই পুনৰ গণনা কৰা হয়, যাতে প্ৰতিটো মান পৃথকে পৃথকে পুনৰ স্কেন কৰিব নলাগে।
- অনমনীয় ৱাল-ক্লক আৰু জাগ্ৰত হোৱাৰ পিছৰ হুক: `now_ns` / `now_ms`-এ প্ৰতিটো চক্ৰৰ ইজেকিউটৰে কেছ কৰি ৰখা মনোটনিক ঘড়ী পঢ়ে; `wall_clock_us` / `wall_clock_ms`-এ অনমনীয় কেলিব্ৰেচনৰ জৰিয়তে সঘন `clock_gettime` ছিষ্টেম কল পৰিহাৰ কৰে; `register_wake_hook`-এ কানেকচন পুল বা ষ্টেট মেচিনক প্ৰজন্ম অনুসৰি কাৰ্নেলৰ পৰা জাগ্ৰত হৈ উভতি অহাৰ পিছৰ নিম্ন-খৰচীয়া কলবেক ৰেজিষ্টাৰ কৰিবলৈ অনুমতি দিয়ে।
- ভাৰিত গোট-সূচীকৰণ: সহায়ক সূচীকৰণ গোটসমূহ ন্যূনতম স্কেল কৰা ভাৰ্চুৱেল ৰান-টাইম অনুসৰি শ্ৰেষ্ঠটো বাছি লয়; অংশ হিচাপৰ ৰূপান্তৰত পূৰ্ব-গণনা কৰা ফিক্সড-পইণ্ট বিপৰীত মান ব্যৱহাৰ কৰা হয়, যাৰ ফলত কেৱল এবাৰ গুণ-যোগ আৰু এবাৰ সোঁফালে শিফ্ট কৰিলেই হিচাপ সম্পূৰ্ণ হয়, আৰু আৰু পূৰ্ণসংখ্যা ভাগ কৰিব নালাগে; প্ৰতিটো পোলিংত ৱাল-ক্লকৰ পাৰ্থক্য অনুসৰি হিচাপ কৰা হয়, আৰু একক হিচাপৰ ওপৰসীমা হিচাপে সহযোগী স্লাইচিং ব্যৱহাৰ কৰা হয়। অপাৰেটিং ছিষ্টেমে কোৰ-থ্ৰেডটো প্ৰি-এম্পট কৰা সময় সেই সময়ৰ গোটত নথকায়; `poll`-ৰ ভিতৰত প্ৰকৃত ব্লকিং ঘটিলেও কেৱল এটা স্লাইচ হিচাপ কৰা হয়, কাৰণ তেতিয়া ই সমগ্ৰ কোৰটো এককভাৱে দখল কৰি থাকে, আৰু ব্লকিং কাৰ্যসমূহ মূলতঃ ব্লকিং পুলক দিয়া হ’ব লাগে; সহায়ক গোট কেতিয়াও ব্যৱহাৰ নকৰা কোৰসমূহে আইডল ৰিছেট সম্পূৰ্ণৰূপে উপেক্ষা কৰে।
- idle মেমৰী reclaim: 1 Hz reclaim hook loop-ৰ সৈতে আগবাঢ়ে; slot table, buffer pool বা driver-এ idle physical মেমৰী ঘূৰাই দিব পাৰে, dedicated timer task প্ৰয়োজন নাই; hook generation-যুক্ত dense slot table-ত ৰখা, deregister আৰু liveness check — দুটোই constant time; beat snapshot একেই buffer পুনৰ্ব্যৱহাৰ কৰে, steady state-ত allocation নকৰা হয়; task slot table-ৰ idle size class-বোৰো এই beat-ত থাকে, আৰু ক্যাচ ব্লক থাকিলেহে next reclaim time park limit-ত যোগ কৰা হয়।
- lazy-start ব্লকিং পুল: প্ৰথম blocking task-ইহে worker thread সৃষ্টি কৰে; idle timeout-ৰ পিছত thread নিজে exit কৰে; blocking ক্ষমতা ব্যৱহাৰ নকৰাকোৰ thread-ৰা নধৰে; result lock-free single-value channel-ৰে ঘূৰাই দিয়া হয়; wait-ৰ পক্ষ-এ polling-ত লক নধৰে, cancellation আৰু pool shutdown — দুটোই definite error-ত ৰূপান্তৰিত হয়।
- ক্ৰমিক সন্ধা: এক্সেকিউচাৰে প্ৰথমে ৰুট জাগোৱা বন্ধ কৰে, তাৰপিছত সক্ৰিয় টাছক বাতিল, টাইম হুইল খালী, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু শেষত ড্ৰাইভৰ মুক্ত কৰে; পিছত অহা জাগোৱাবোৰে কেৱল বন্ধ হৈ গৈ থকা ছিগনেলত মিলাই।
- `no_std` + `alloc` dual-track: default `std` feature-ই system clock, blocking thread pool আৰু stdlib error conversion প্ৰদান কৰে; default feature বন্ধ কৰিলে, scheduling kernel, timer wheel আৰু ticket inbox সম্পূৰ্ণ compile কৰি; local state-ত unified slot interface-য়ে ধৰি থাকে; bare-metal platform-ত `register_bare_tls_hook`-ৰে "current core number + per-core slot pointer" callback দাখিল কৰিব পাৰি; দাখিল নকৰিলে core 0-ৰ built-in static slot-লৈ ফলবাক কৰা হয়।

## ফাইল সজনি

- `src/lib.rs`: পেকেজ-স্তৰৰ সাৰাংশ আৰু প্ৰকাশিত ইণ্টাৰফেচসমূহ এক্সপ’ৰ্ট কৰা হয়।
- `src/task/`: টাস্ক হেডাৰ, অফছেট ৰেফাৰেন্স কাউণ্টিং, ষ্টেট মেচিন আৰু আদিম টাস্ক হেণ্ডল।
- `src/slab.rs`: প্ৰতিটো কোৰৰ আকাৰ-শ্ৰেণীভেদে টাস্ক-ছ্লট কেছ, 16 KiB পেজিং ব্লক আৰু পেজ-স্তৰৰ পুনৰুদ্ধাৰ।
- `src/tls.rs`: কোৰ-স্থানীয় অৱস্থাৰ একীকৃত ছ্লট, হোষ্ট-থ্ৰেড-স্থানীয় অৱস্থা আৰু নেটিভ-কোৰ ছ্লট কলবেক।
- `src/cold_mutex.rs`: কোল্ড-পাথ মিউটেক্স: হোষ্ট `Mutex` বা নেটিভ-কোৰ এক-বাইট স্পিন লক।
- `src/portable.rs`: পেনিক কনভাৰ্জেন্স, ৰেফাৰেন্স-কাউণ্ট অভিযৱায়ৰ ফলত পৰিচালনা বন্ধ আৰু য়িল্ড কৰি পিছুৱাই যোৱা।
- `src/waker.rs`: দুই-পাথ ৱেকাৰ টেবুল, ঋণ লোৱা ৱেকাৰ আৰু কোৰ-পাৰ হোৱা টিকট ইনবক্স।
- `src/queue/`: ৰেডি ৰিং, অভিযৱা লিংকড-লিষ্ট, সহযোগী বাজেট আৰু কোৰ কন্টেক্স্ট।
- `src/sched/`：টাইম-স্লাইচ সহযোগী প্ৰিএম্পচন আৰু ভাৰিত ন্যায্য কিউ（`SchedGroup`、`maybe_yield`、`need_preempt`）。
- `src/timer/`：টাইম-হুইল, নিদ্ৰা আৰু টাইমআউট প্ৰিমিটিভ, আৱৰ্তী টাইমিং, স্থানতে পুনৰ ইনষ্টল কৰিব পৰা `TimerSlot`, 1 Hz পুনৰুদ্ধাৰ হুক（`ReclaimSlot`）আৰু জাগোৱাৰ পিছৰ হুক।
- `src/blocking.rs`: প্ৰয়োজন অনুসৰি সৃষ্টি আৰু আইডল হ’লে বন্ধ হোৱা ব্লকিং থ্ৰেড পুল (কেৱল `std`-ত)।
- `src/blocking_job.rs`：ব্লকিং টাস্ক টাইপ-এৰেজাৰ ইউনিট, ফলাফলৰ একক-মূল্য স্লট আৰু `BlockingHandle`（কেৱল `std`）。
- `src/stack.rs`：কৰ্মী-থ্ৰেড ষ্টেকৰ তলৰ সীমা গণনা（`worker_stack_byte`，কেৱল `std`）。
- `src/exec/`: ইজেকিউটৰ লুপ, ছিষ্টেম ঘড়ী আৰু বন্ধকৰণৰ ক্ৰম।
- `src/step.rs`：হোষ্ট ইভেণ্ট লুপৰ বাবে নন-ব্লকিং এক-ধাপীয়া ড্ৰাইভ ব্ৰিজ（`Executor::poll_step`、`StepOutcome`）。
- `src/fast_wake.rs`：তিনি-অৱস্থা কোৰ নিদ্ৰা এজ-গেটেড `CoreState` আৰু শূন্য-এটমিক প্ৰত্যক্ষ সংযোগ জাগোৱা হেণ্ডল `TaskWakeRef`।
- `src/ui_wake.rs`：থ্ৰেড-পাৰ এজ মৰ্জ কৰা হোষ্ট UI জাগোৱা ব্ৰিজ `UiWakeBridge`।
- `src/join.rs`: টাস্ক জয়েন হেণ্ডল আৰু ফলাফলৰ সম্প্ৰসাৰণ।
- `src/comb.rs`: শূন্য-আৱণ্টনৰ `join`, `try_join`, `select` আৰু `Either`।
- `src/error.rs`: টাস্ক বিফল হোৱাৰ কাৰণ।
- `examples/exec_loop.rs`: সম্পূৰ্ণ প্ৰদৰ্শন: টাস্ক সৃষ্টি, য়িল্ড, টাইমাৰ, ব্লকিং আৰু বন্ধকৰণৰ সময়ত পৰিষ্কাৰকৰণ।

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

```rust
//! deterministic mock backend-ত `Executor` চালনা কৰা: task derive কৰা,
//! cooperative yield, sleep/interval/timeout-ৰ বাবে wait, blocking
//! closure offload, 1 Hz reclaim hook mount, আৰু executor destruct
//! কৰাৰ সময়ত background task cancel-ৰ প্ৰদৰ্শন।

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// reclaim beat count গণনা কৰা।
struct TickHook {
  /// প্ৰাপ্ত beat-ৰ সংখ্যা।
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ধনি future-টো drop কৰিলে এটা flag set কৰা।
struct DropProbe {
  /// main thread-ৰ সৈতে share কৰা flag।
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// collect কৰা value-ৰ প্ৰদৰ্শন।
struct Summary {
  /// derived task-ৰ output, `JoinResultExt`-ৰে পঢ়া।
  joined: u32,
  /// free entry-ৰ পৰা derived task-ৰ output।
  nested: u32,
  /// offloaded blocking closure-ৰ output।
  offloaded: u32,
  /// ৰুট future sleep-ৰ সময়ত প্ৰাপ্ত reclaim beat-ৰ সংখ্যা।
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
    // derived task value-ৰ আগত তেজেকোৰা yield কৰে।
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry-এ এই thread-ৰ entry context-লৈ pointer কৰে।
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure core-ৰ বাহিৰত চলি, loop-ৰে result পুনৰ্বৰ্তন কৰে।
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // প্ৰতি-পাৰিৱৰ্তন-ত একটাকৈ beat, একেই 4 KiB timer wheel-ই supply কৰে।
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // inner sleep deadline-ৰ তুলাত, race-টো timeout আগতে শেষ কৰে।
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // cancel কৰা task-এ cancel report কৰে, return value নকৰে।
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // simulated clock একটাকৈ interval পার হ'লে, 1 Hz hook trigger কৰে।
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // background task-এ এইখিনিত park কৰে; executor drop-ই cancel কৰে।
    // probe future-ই capture কৰে, সেয়েহে unpoll-কৰা task-ও drop কৰে।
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

সম্পূৰ্ণ প্ৰদৰ্শন `examples/exec_loop.rs`-ত চোৱা যাওক, নিৰ্দিষ্টকৰী পৰীক্ষা ব্যাকএণ্ডত চলাই।

## ইণ্টাৰফেচ

### এক্সেকিউচাৰ

`Executor<D, C = SystemClock>`-এ `std`-ৰ অধীনত ডিফল্টভাৱে ছিষ্টেম ক্লকৰ সৈতে বান্ডল হয় আৰু এটা কোৰ কন্টেক্স্টক এটা ড্ৰাইভাৰৰ সৈতে একত্ৰিত কৰে; বেয়াৰ-মেটল `not(feature = "std")` অৱস্থাত ছিষ্টেম ক্লক নথকা বাবে `Executor<D, C>`-এ ক্লকৰ টাইপ স্পষ্টভাৱে দিব লাগিব। একেটা জেনেৰিক কাৰ্যান্বয়নে দুয়োটা বিল্ড একেলগে সমৰ্থন কৰে, আৰু লুপ আৰু বন্ধ কৰাৰ ক্ৰম কেৱল এবাৰেই লিখিব লাগে।

- `new`、`with_tick_ns`、`with_driver_clock`、`with_clock`、`with_clock_and_tick_ns`：ক্ৰমে ছিষ্টেম ক্লক（ডিফল্ট বা নিৰ্দিষ্ট টিক-ইণ্টাৰভেল）, ড্ৰাইভাৰৰ নিজস্ব ক্লক বা যিকোনো ক্লক ব্যৱহাৰ কৰি নিৰ্মাণ কৰে; `new` আৰু `with_tick_ns` কেৱল `std`-ৰ অধীনত উপলব্ধ।
- `driver`、`ctx`、`local_wake`、`enter`、`core_state`：ড্ৰাইভাৰ, কোৰ কন্টেক্স্ট, লুপ জাগোৱা হেণ্ডল লোৱা, কন্টেক্স্টত প্ৰৱেশ কৰা, অথবা সংশ্লিষ্ট কোৰৰ `CoreState` নিদ্ৰা এজ-গেট লাভ কৰা।
- `spawn`、`spawn_in`、`set_group_share`、`group_share`：ডিফল্ট গ্ৰুপ বা নিৰ্দিষ্ট `SchedGroup`-ত টাস্ক স্পন কৰা, আৰু শিডিউলিং গ্ৰুপৰ শ্বেয়াৰ সেট বা পঢ়া।
- `spawn_blocking`、`set_blocking_cfg`：ব্লকিং ক্লোজাৰ জমা দিয়া আৰু পুল সৃষ্টিৰ আগতে তাৰ কনফিগাৰেচন সেট কৰা; দুয়োটা কেৱল `std`-ৰ অধীনত থাকে।
- `set_poll_budget`、`poll_budget`、`set_backoff_from_profile`：পলিং বাজেট ইনষ্টল বা পঢ়া; `PollBudget`-ক সহযোগী টাস্ক বাজেট আৰু ইউজাৰ-মোড বিজি পলিং বাজেটত ভাগ কৰা হৈছে, `from_mode`-এ `PollMode::BusyPoll`-ক `MAX_BUSY_POLL_US`（50 µs）-ৰ অধিক নহ'ব পৰা স্পিনিং ৱিণ্ড'ত মেপ কৰে, আনহাতে বাকী অপেক্ষা-নীতিসমূহে ইণ্টাৰপ্ট বাজেট অক্ষুণ্ণ ৰাখে; `set_backoff_from_profile`-এ হাৰ্ডৱেৰ প্ৰ'ফাইলৰ স্পিনিং আৰু য়ীল্ডিং গভীৰতা গ্ল'বেল বেকঅফ কনফিগাৰেচনত লিখে।
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`：1 Hz পুনৰুদ্ধাৰ হুক বা ব্লকিং অপেক্ষা সমাপ্ত হোৱাৰ পিছত ট্ৰিগাৰ হোৱা জাগোৱা কলবেক ইন/আনৰেজিষ্টাৰ কৰা।
- `set_ui_wake`、`clear_ui_wake`：`UiWakeBridge` ইনষ্টল বা আনইনষ্টল কৰা; দূৰৱৰ্তী জাগোৱাৰ সময়ত হোষ্ট UI ইভেণ্ট লুপ ট্ৰিগাৰ মৰ্জ কৰা, আৰু প্ৰতিটো `poll_step` আৰম্ভ হোৱাৰ সময়ত এজ লেচ স্বয়ংক্ৰিয়ভাৱে পুনৰ ইনষ্টল কৰা।
- `block_on`: ৰুট future চালনা। প্ৰতি-round-ত আগতে cross-core ticket clear, timer wheel আৰু reclaim beat advance, এক round cooperative budget চালনা; single-core fast path-ত local queue, pending ticket, বা ৰুট wake-ত কাৰ্য থাকিলে পোনপটীয়াকৈ next round-লৈ যায়, তিনিওটা empty হ'লেহে wait কৰে। Timer নথাকৈ আৰু driver-ৰ `has_dirty_reclaim()` false হ'লে `None`-ই infinite block, নহ'লে nearest deadline-ত bounded wait। Local empty queue check-ত length count পঢ়ে, ready ring scan নকৰে। Timer wheel-ত deadline নাই, reclaim hook নাই, driver clean — এই round-ত clock পঢ়া skip, reading আগৰ advance-ৰ সৈতে থাকে; তাৰ পিছত mount কৰা relative deadline আৰু periodic beat-এ clock-ৰে reading refresh কৰি, absolute time-লৈ resolve কৰে। নিজৰ driver-ৰ future-ৰ ভিতৰত re-entry-ত direct error।
- `poll_step`：নন-ব্লকিংভাৱে এটা লোকেল বাজেট পৰ্যায় আগবঢ়োৱা; I/O গ্ৰহণ কৰাৰ সময়ত কেৱল `Duration::ZERO` ব্যৱহাৰ কৰি কলিং থ্ৰেডক ব্লক নকৰে, আৰু হোষ্ট UI ইভেণ্ট লুপে পৰৱৰ্তী শিডিউলিং নিৰ্ধাৰণ কৰিবলৈ `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` ঘূৰাই দিয়ে।
- `Clock` আৰু `LocalSpawn` আৱাসন কৰে; ধ্বংস কৰণত স্থিৰ ক্ৰমে ছিগনেল বন্ধ, টাছক বাতিল, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু ড্ৰাইভৰ মুক্ত কৰে।

`SystemClock`-ই `Instant`-ক origin কৰি, reading-ত monotonic nanosecond, system suspend time exclude কৰি, `std`-ৰ মাত্ৰ। Bare-metal-ত caller-ই `with_clock`-ৰে নিজৰ `Clock` দি কৰে।

### কোৰ কনটেক্স্ট আৰু টাছক

`CoreContext` ৰেডি চেডি, সক্ৰিয় টাছক টেবল, টাইম হুইল, ক্ৰছ-কোৰ টিকেট ইনবক্স আৰু ব্লকিং পুল ৰাখে।

- `new`, `with_now_ns`: শূন্যৰ পৰা বা দিয়া পঢ়নিৰ পৰা সৃষ্টি কৰে।
- `enter`：`CoreGuard` ডিষ্ট্ৰাক্ট হোৱালৈকে কন্টেক্স্টত প্ৰৱেশ কৰা; `spawn` আৰু `spawn_in`-এ ডিফল্ট গ্ৰুপ বা নিৰ্দিষ্ট গ্ৰুপত টাস্ক স্পন কৰে; `set_group_share` আৰু `group_share`-এ গ্ৰুপ শ্বেয়াৰ পঢ়ে বা সেট কৰে।
- `drive_budget`, `drive_until_idle`, `drain_remote`: এটা ক'অ'পাৰেটিভ বাজেট পাক চলাওক, খালীলৈকে চলাওক, বা কেৱল ৰিম'ট টিকেট প্ৰসিদ্ধ কৰক।
- `advance_time`、`now_ns`、`now_ms`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：টাইমলাইন আগবঢ়োৱা আৰু কুৱেৰী কৰা; `next_deadline_ns`-এ প্ৰতিটো মাউণ্ট, আনৰেজিষ্ট্ৰেচন আৰু এডভান্সৰ সময়ত আপডেট হোৱা কেচ পঢ়ে, আৰু কুৱেৰী কৰাটোৱে টাইম-হুইলক ব'ৰ' নকৰে।
- `next_slab_reclaim_ns`：টাস্ক-স্লট খালী হোৱাৰ পুনৰুদ্ধাৰৰ পৰৱৰ্তী 1 Hz টিক; কেৱল কেচ কৰা ব্লক থাকিলেহে ফলাফল ঘূৰায়; পঢ়াৰ মূল্য ইতিমধ্যে `u64::MAX` হৈ পৰৱৰ্তী টিকত ওভাৰফ্ল' হ'লে `None` ঘূৰায়।
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`；`wall_clock_us`、`wall_clock_ms`、`set_wall_clock_us`、`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` কেৱল `std`-ৰ অধীনত থাকে।

ৰেডি কিউ `CoreContext::drive_budget` আৰু `has_queued`-ৰ দ্বাৰা চালিত হয়; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` আৰু `clear` হৈছে ক্ৰেটৰ ভিতৰৰ বিন্যাস-বিৱৰণ। `drive_budget`-এ `DriveStat { polled, has_more }` ঘূৰাই দিয়ে। `COOP_BUDGET` হৈছে প্ৰকাশিত সহযোগী বাজেট; ৰিংৰ ধাৰণক্ষমতা, LIFO-ৰ ক্ৰমাগত টানি উলিওৱাৰ সীমা আৰু স্থিৰ আকাৰসমূহ ক্ৰেটৰ ভিতৰৰ বিন্যাস-কনষ্টেণ্ট, বাহ্যিকভাৱে নাম নিদিয়া হয়।

- মুক্ত এণ্ট্ৰিপইণ্টসমূহ: `spawn_local`、`try_spawn_local`、`spawn_local_in`、`try_spawn_local_in`、`sched_group`、`set_group_share`、`try_set_group_share`、`group_share`、`try_group_share`-এ বৰ্তমান প্ৰৱেশ কৰা কন্টেক্স্টৰ বাবে টাস্ক ডেলিভাৰি কৰে আৰু গ্ৰুপৰ ওজন কুৱেৰী বা সমন্বয় কৰে।
- সহযোগী সময়-ত্যাগ আৰু প্ৰিএম্পচন: `yield_now`-এ `YieldNow` ঘূৰাই দি এবাৰ সময় ত্যাগ কৰে আৰু পুনৰ্বিন্যাসৰ নিয়ন্ত্ৰণ FIFO প্ৰান্তলৈ দিয়ে; `maybe_yield`-এ `MaybeYield` ঘূৰাই দিয়ে আৰু কেৱল সময়-খণ্ড শেষ হ'লেহে সময় ত্যাগ কৰে; `need_preempt`, `preempt_slice_ns` আৰু `set_preempt_slice_ns`-এ প্ৰতিটো কোৰৰ সহযোগী সময়-খণ্ড পঢ়ে আৰু কনফিগাৰ কৰে (ডিফ'ল্ট `DEFAULT_PREEMPT_SLICE_NS`)।
- ভাৰিত সেডিউলিং গ্ৰুপ: `SchedGroup`-এ (`DEFAULT`, `from_raw`, `as_u8`, `index` সহ) গ্ৰুপৰ নম্বৰ নিৰ্দেশ কৰে; ইয়াৰ সৰ্বাধিক মান `MAX_SCHED_GROUP` আৰু ডিফ'ল্ট ভাৰ `DEFAULT_SHARE`।
- শূন্য-আৱণ্টন কম্বিনেটৰ: `join`, `try_join`, `select` আৰু `Either`-এ আহ্বানকাৰীৰ ষ্টেকত স্থিৰ সংখ্যক অপাৰেণ্ড লৈ সমান্তৰালভাৱে প'লিং কৰে বা প্ৰতিযোগিতা কৰে।
- টাস্ক হেণ্ডল: `RawTask`-এ টাস্ক-স্তৰৰ সেডিউলিং, বাতিলকৰণ, জগনি আৰু সংযোগ প্ৰদান কৰে; `TaskSched` হৈছে টাস্কৰ সৈতে থকা সেডিউলাৰ চুক্তি; `TaskHdr` হৈছে স্থিৰ 56 বাইটৰ টাস্ক হেডাৰ; `current_owner_id`-এ বৰ্তমান থ্ৰেডটোৰ মালিকৰ নম্বৰ ঘূৰাই দিয়ে।

`JoinHandle<T>`-ৰ join task completion notification-ৰে FIFO end-ত queue কৰা হয়, nearest wake slot-ত নকৰা হয়: just-completed task-ৰ same-level tasks সাধাৰণতে same round-ত শেষ হয়, join-ৰ পক্ষ-ক আগতে চলালে পুনৰ block কৰিব। `JoinHandle<T>`-ই `Future<Output = ExecResult<T>>` implement কৰে; `std`-ত এই alias `io::Result<T>`, bare-metal-ত allocation-নিৰপেক্ষ `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` আৰু `abort` প্ৰদান কৰে। `JoinResultExt`-ই result-ত `exec_error`, `is_cancelled`, `is_panicked` আৰু `unwrap_or_cancel` প্ৰদান কৰে, cancellation আৰু panic — দুটা পৃথক কৰি handle কৰিব পাৰি।

### টাইমাৰ

`TimerWheel` হৈছে চাৰি-স্তৰীয় বিটমেপ টাইম-হুইল; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns`-এ মাউণ্ট, বাতিল, আগবঢ়া আৰু পৰীক্ষাৰ কাৰ্যকলাপ কভাৰ কৰে; `SLOT_CNT` আৰু `WHEEL_SPAN` হৈছে ক্ৰেটৰ ভিতৰৰ বিন্যাস-কনষ্টেণ্ট, `NS_PER_TICK` হৈছে প্ৰকাশিত ডিফল্ট স্কেল, আৰু `NS_PER_TICK_NZ` হৈছে স্কেল-কনষ্ট্ৰাক্টৰে ব্যৱহাৰ কৰা ইয়াৰ `NonZeroU64` ৰূপ; `tick_ns` আৰু `span_ns`-এ চলি থকা স্কেল আৰু প্ৰকাশ কৰিব পৰা সৰ্বাধিক সময় জানায়। `WHEEL_SPAN` সদায় স্কেলৰ সংখ্যা অনুসৰি গণনা কৰা হয় (2²⁴ টিক), সেয়েহে `span_ns = WHEEL_SPAN × tick_ns`: ডিফল্টত 1 ms প্ৰায় 4.7 ঘণ্টা, 250 µs প্ৰায় 70 মিনিট, আৰু 125 µs প্ৰায় 35 মিনিট।

`sleep` আৰু `sleep_until`-এ মেমৰি আৱণ্টন নকৰাকৈ অন্তৰ্নিহিত `TimerNode`-যুক্ত `Sleep` ঘূৰাই দিয়ে; ন'ডটো প্ৰথমবাৰ প'লিং হোৱাৰ সময়তে স্থানীয়ভাৱে আৰম্ভ হয়। সেয়েহে অন্তৰ্নিহিত ফিউচাৰ ইতিমধ্যে সাজু থাকে; কেৱল সময়সীমা লিখি ন'ড নিৰ্মাণ নকৰা `Timeout`-এ কেৱল সমাপ্তি-সময়ৰ বিৱৰণ লিখে, আৰু `node`-এ প্ৰথমবাৰ প'লিং হোৱাৰ আগতে `None` ঘূৰাই দিয়ে। `timeout` আৰু `timeout_at`-এ `Timeout<F>` ঘূৰাই দিয়ে, আৰু টাইমআউট হ'লে `Elapsed` ৰিপ'ৰ্ট কৰে; `interval`-এ `Interval` ঘূৰাই দিয়ে, আৰু `tick`-এ নিয়মিত ব্যৱধানে আগবাঢ়ি আগতে জমা হোৱা টিকবোৰ বাদ দিয়ে। `Deadline`-এ `Instant` (কেৱল `std`) বা নেন'ছেকেণ্ডৰ মান গ্ৰহণ কৰে। `TimerSlot` হৈছে পুনৰ ব্যৱহাৰযোগ্য টাইমাৰ স্লট, যাক স্থানীয়ভাৱে বাৰে বাৰে `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` আৰু `poll_elapsed` কৰিব পাৰি; একে সমাপ্তি-সময়ত পুনৰ স্থাপন কৰিলে ইয়াৰ অপাৰেচন শূন্য হয়।

`now_ns`, `now_ms`, `try_now_ns` আৰু `try_now_ms`-এ বৰ্তমান কনটেক্সটত প্ৰৱেশ কৰাৰ সময়ৰ মন'টনিক ঘড়ী পঢ়ে; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` আৰু `try_set_wall_clock_us` (কেৱল `std`)-এ ইনাৰ্শিয়েলভাৱে কেলিব্ৰেট কৰা Unix ৱাল-ক্লক পঢ়ে-লিখে।

`register_reclaim`, `try_register_reclaim` আৰু `unregister_reclaim`-এ কনটেক্সটত প্ৰৱেশ কৰা 1 Hz ৰিক্লেইম হুকবোৰ পৰিচালনা কৰে; ইয়াৰ ব্যৱধান `RECLAIM_INTERVAL_NS`। `TimerStat { fired, reclaimed }`-এ এটা প্ৰগ্ৰেছৰ ভিতৰত সক্ৰিয় হোৱা ন'ডৰ সংখ্যা আৰু নিৰ্বাহিত হুকৰ সংখ্যা ৰিপ'ৰ্ট কৰে। `ReclaimId`-এ মালিক কনটেক্স্ট আৰু প্ৰজন্ম-সহ স্লট কী ৰেকৰ্ড কৰে, আৰু ই `!Send`। `ReclaimSlot`-এ হোষ্ট ষ্ট্ৰাকচাৰৰ ভিতৰত RAII-ৰ সহায়ত আইডেম্পটেণ্ট ৰেজিষ্ট্ৰেচন আৰু ডিষ্ট্ৰাকচনৰ সময়ত আন-ৰেজিষ্ট্ৰেচন পৰিচালনা কৰে। `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` আৰু `WakeHookId`-এ কাৰ্নেলৰ ব্লকিং অপাৰেচন সমাপ্ত হোৱাৰ পিছত তৎক্ষণাৎ নিৰ্বাহ হোৱা কম-খৰচীয়া কলবেকবোৰ পৰিচালনা কৰে।

`WeakReclaim<T>` ৰে `Rc<T>` ক দুৰ্বল পৰামৰ্শলৈ ৰূপান্তৰ কৰি নিবন্ধন কৰে, পুনৰ্প্ৰাপ্তি প্ৰভাৱে মালিকৰ জীৱনকাল বৃদ্ধি নকৰে: প্ৰতি প্ৰভাৱত এবাৰ উন্নীত কৰাৰ চেষ্টা কৰা হয়, মালিক মুক্ত হ'লে শূন্য ক্ৰিয়া হৈ পৰে, `is_alive` আৰু `has_reclaim` দুয়ো `false` ঘূৰাই দিয়ে, খালী চক্ৰ ইয়াৰ ভিত্তিত অসীমকাললৈ থিয়াই ৰাখে। `new` ৰে মালিকক পেকে, `is_alive` ৰে প্ৰত্যক্ষভাৱে সঁচা পৰীক্ষা কৰে।

ঘড়ী `u64::MAX`-লৈ আগবাঢ়ি যোৱাৰ পিছত পৰৱৰ্তী টিক নাথাকে: ৰিক্লেইম সমাপ্তি-সময়ৰ প্ৰশ্নে `None` ঘূৰাই দিয়ে, আৰু ট্ৰিগাৰকৰণকো সমাপ্তি-সময় নথকা হিচাপে গণনা কৰা হয়। ফলত চক্ৰটো শূন্য-টাইমআউটৰ ক্ষেত্ৰত ঘূৰি নাফুৰে আৰু হুকবোৰো প্ৰতিটো ৰাউণ্ডত পুনৰ নিৰ্বাহ নহয়।

### ব্লকিং পুল

blocking pool `std` feature-ৰ ভিতৰত। `BlockingPool`-ই first `spawn`-তহে first worker thread সৃষ্টি কৰে; `idle_timeout` পার হ'লে thread নিজে exit কৰে।

- `new(cfg)` আৰু `with_wake(cfg, wake)`: কনফিগাৰেশ্যন অনুসৰি প'ল সৃষ্টি কৰে, পিছটোৱে চক্ৰ উপজাগৰ উৎস লগালে।
- `spawn`: ক্ল'জাৰ প্ৰেচাই কৰি `BlockingHandle<R>` ঘূৰাই দিয়ে।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: পৰিমাণ চাওক বা পুল বন্ধ কৰক।
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ডিফ'ল্ট সৰ্বাধিক সীমা `DEFAULT_MAX_THREAD` আৰু ডিফ'ল্ট নিষ্ক্ৰিয়তা-সময়সীমা `DEFAULT_IDLE_TIMEOUT`। `WorkerInit` হৈছে প্ৰতিটো ৱৰ্কাৰ থ্ৰেডে প্ৰথম টাস্কৰ আগতে এবাৰ নিৰ্বাহ কৰা হুক; ডিফ'ল্টত ইয়াৰ কোনো অপাৰেচন নাই, কিন্তু প্লেটফৰ্মে ইয়াৰ সহায়ত শক্তি-দক্ষ কোৰবোৰৰ বেণ্ডিং বা বেকগ্ৰাউণ্ড QoS সেট কৰিব পাৰে।
- `BlockingHandle`-এ `Future<Output = io::Result<R>>` আৱাসন কৰে, `is_finished`, `cancel` আৰু `abort` প্ৰদান কৰে, হেণ্ডল পেলি দিলে টাছক বাতিল হয়।
- `spawn_blocking`, `try_spawn_blocking` আৰু `worker_stack_byte`: বৰ্তমান কনটেক্সটলৈ ক্ল'জ জমা দিয়ে, অথবা ৱৰ্কাৰ থ্ৰেডৰ ষ্টেকৰ নিম্নসীমা গণনা কৰে (অন্ততঃ 8 MiB, `RUST_MIN_STACK` অনুসৰি)।

### ক্ৰছ-কোৰ ৱেকিং আৰু ত্ৰুটী

- `WakeDrainQueue` আৰু `WakeReturn`: `WakeDrainQueue` হৈছে মালিক থ্ৰেডৰ ফালৰ টিকেট গ্ৰহণকাৰী ইনবক্স; `set_remote_wake`-এ চক্ৰাকাৰ জগনি উৎস ইনষ্টল কৰে। `WakeReturn` হৈছে দূৰৱৰ্তী থ্ৰেডলৈ দিয়া প্ৰডিউচাৰ হেণ্ডল। ক্ৰছ-কোৰ টিকেট পোনপটীয়ে টাস্কৰ ৰেকৰ্ড কৰা ইনবক্স পইণ্টাৰত পৰে; কোনো ৰেজিষ্ট্ৰি বা লকৰ মাজেৰে নাযায়। ইনবক্সবোৰ প্ৰজন্ম অনুসৰি পুনৰ ব্যৱহাৰ কৰা হয়; প্ৰজন্ম নিমিলা টিকেট মূল প্ৰেৰকলৈ যেনেকৈ আছে সেইকৈ ঘূৰাই দিয়া হয়, আৰু কনটেক্সট ধ্বংস হ'লে সেইবোৰ প্ৰক্ৰিয়াৰ আভ্যন্তৰীণ পুনৰ্ব্যৱহাৰ পুললৈ উভতি যায়।
- `CoreState` আৰু `TaskWakeRef`: `CoreState`-এ ক্ৰছ-থ্ৰেড স্লিপিং এজ-গেটিং সংকুচিত কৰে আৰু `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` তথা `CORE_PENDING`—এই চাৰিটা স্থিতি-কনষ্টেণ্ট ৰপ্তানি কৰে। `TaskWakeRef` হৈছে 8 বাইটৰ শূন্য-এটমিক প্ৰত্যক্ষ জগনি হেণ্ডল; মালিক থ্ৰেডত ইয়াৰ নিৰ্মাণ, জগনি আৰু মুক্তি—সকলো শূন্য-এটমিক।
- `UiWakeBridge`: প্লেটফৰ্মৰ `UiWakeAdapter`-ক কেন্দ্ৰ কৰি ক্ৰছ-থ্ৰেড জগনি সংকেতবোৰ একত্ৰিত কৰে আৰু `new`, `adapter`, `is_armed` তথা `rearm_latch` প্ৰদান কৰে।
- `BareCoreTlsSlot` আৰু `register_bare_tls_hook`: কেৱল `not(feature = "std")` হ'লে উপলব্ধ; বেয়াৰ-মেটেল প্লেটফৰ্মত প্ৰতিটো কোৰৰ স্থিৰ স্লট আৰু কলবেক প্ৰকাশ কৰিবলৈ ব্যৱহাৰ কৰা হয়।
- `ExecError`：কাৰ্য বাতিল, কাৰ্য পেইনিক, এক্সিকিউটৰৰ অভাৱ আৰু এক্সিকিউটৰ বন্ধ হৈ যোৱাৰ ক্ষেত্ৰ পৃথক কৰে; `std`-ৰ অধীনত ইয়াক `std::io::Error`-লৈ ৰূপান্তৰ কৰা হয়, বেয়াৰ-মেটেলত `hio_trait::IoError`-লৈ ৰূপান্তৰ কৰা হয় আৰু নিৰ্দিষ্ট কাৰণটো মূল ছিষ্টেম ক’ড ফিল্ডত এনক’ড কৰা হয়, ফলত `JoinResultExt`-এ এতিয়াও বাতিল আৰু পেইনিক পৃথক কৰিব পাৰে। `TaskWakeRef`-এ 8 বাইটৰ শূন্য-এটমিক হেণ্ডল বজাই ৰাখে, `TaskHdr`-এ 56 বাইট বজাই ৰাখে; দুয়োটাৰ আকাৰ কম্পাইল-সময়ৰ `assert_size!`-এ নিশ্চিত কৰি ৰাখে।

## প্ৰাৱণতা মূল্যায়ন বিতং

${ ./bench/detail.md }
