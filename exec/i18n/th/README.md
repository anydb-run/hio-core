# hio_exec

เคอร์เนลจัดตารางคอร์เดียวของ hio — เธรดระบบปฏิบัติการหนึ่งตัวผูกครองคอร์ execution ตัวหนึ่ง ภารกิจ คิวพร้อมทำงาน ล้อเวลา และโพลล์บล็อกกิ้งทั้งหมดเป็นของเธรดนั้น hot path ของการจัดตารางไร้ล็อก ไร้คำสั่งอะตอมมิก

ส่วนบนได้รับสามสิ่งจากเคอร์เนล: สร้างและปลุกงาน, ปลุกงานตาม deadline, ส่งการเรียกบล็อกให้เทรดนอกเคอร์เนล เหตุการณ์เสร็จสมบูรณ์ถูกป้อนโดย driver ของผู้เรียก จึงทำให้เคอร์เนลตัวเดียวกันทำงานได้ทั้งบน driver ของแพลตฟอร์มจริงและบน backend ทดสอบแบบ deterministic ในหน่วยความจำล้วน ๆ

## การประเมินประสิทธิภาพ

${ ./bench.md }

## จุดเด่นหลัก

- การนับ reference แบบมี bias: หัวงานขนาด 56 ไบต์ใช้การนับธรรมดาในเทรดเจ้าของ มีเพียง waker ที่ clone ข้าม core เท่านั้นที่ใช้การนับแบบ remote การปลุกในเครื่อง การ clone และการปล่อยล้วนเป็นการอ่าน/เขียนธรรมดา
- สล็อตภารกิจแบบแบ่งเพจ: ขนาด 5 ระดับตั้งแต่ 128 ถึง 2048 ไบต์ จัดแนว 16 ไบต์ ตัดจากเพจ 16 KiB แต่ละคอร์แคชบล็อกว่าง; hot path ของ spawn และเสร็จไม่งอคำสั่งอะตอมมิก; ที่อยู่คงที่ตลอดอายุภารกิจ; เมื่อคืนบล็อกทั้งเพจแล้ว เพจถูกส่งคืนสู่ตัวจัดสรรระดับระบบทันที; ระดับขนาดที่ไม่ถูกใช้ตลอดจังหวะ 1 Hz หนึ่งรอบก็จะคืนบล็อกแคชสู่เพจ คอร์ว่างจึงไม่กักหน่วยความมายนานเกินไป; future ที่ต้องการจัดแนวเกิน 16 ไบต์จะ fallback ไปที่ heap แยก
- ปลุกรากแบบศูนย์อะตอมมิก: ตัวปลุกของ future ราก `block_on` วางตัวนับอ้างอิงและบิตปลุกในหน่วยความจำปกติของเธรดผู้ครอบครอง; ปลุกท้องถิ่น คลอน และ release ไม่กงอคำสั่งอะตอมมิก; เฉพาะตัวปลุกที่คลอนข้ามเธรดจึงยกระดับเป็น strong ref และแจ้ง loop ผ่านฟิลด์อะตอมมิก; การปลุกข้ามคอร์ออกผ่านสล็อต hook ไร้ล็อกหนึ่งจุด ไม่ต้องล็อกต่อครั้งปลุก; เมื่อ shutdown รอสัญญาณข้ามคอร์ในอากาศหมดก่อน แล้วแปลง reference ท้องถิ่นคงเหลือเป็น strong ref count; ตัวปลุกที่มาล่าช้าถูกเธรดสุดท้ายที่ drop เก็บกู้
- loop เข้าบริบทครั้งเดียว: ตัวดำเนินการเข้า context เพียงครั้งเดียวต่อรอบ; wake ticket การเลื่อนเวลา และการขับเคลื่อนภารกิจ reuse สถานะการเข้าครั้งเดียวกัน; รอบไม่มี timer ล่วง lazy sample นาฬิกาทุก 64 รอบเพื่อ reclaim; loop ว่างหรือ loop ท้องถิ่นล้วนไม่เรียกนาฬิกาทุกroundอีก
- สปิน adaptive ที่ปลุกจากไกลขับเคลื่อน: เฉพาะเมื่อบิลเล็ตไหลกลับข้ามคอร์จริง หรือ future รากสังเกต remote wake เท่านั้น spin budget จึง reset เป็น `SHORT_SPIN_CNT`; spin แต่ละครั้งที่ไม่พบงานจะลดครึ่งหนึ่ง; loop I/O คอร์เดียวล้วนจึง zero spin ก่อน kernel wait แต่ burst จากผู้ผลิตฝั่งไกลยังจับ wake ครั้งถัดมาได้ทัน
- ภารกิจไร้ reference: ภารกิจที่ spawn ผ่าน core context บันทึกเฉพาะ context number inbox pointer และ generation เท่านั้น spawn และ release แต่ละครั้งประหยัด reference count หนึ่งครั้ง; บิลเล็ตข้ามคอร์ส่งตรงเข้า inbox นั้น ไม่ต้องสแกน global registry; inbox reuse ตาม generation บิลเล็ตหมดอายุส่งคืน sender ทำให้ late waker ไม่เขียนเข้า context ใหม่
- คิวพร้อมใช้งานแบบ zero-allocation: วงแหวนคงที่ขนาด 2 KB อยู่ในแคชระดับ 1 อย่างถาวร พร้อมช่อง slot ที่เพิ่งตื่นขึ้นหนึ่งช่อง และลิสต์ล้นแบบ intrusive ที่รีใช้ฟิลด์หัวงาน เมื่อภาวะน้ำท่วมลดลง คิวจะกลับไปใช้พื้นที่คงที่ตามเดิม
- การกำหนดเวลาแบบคงที่: วงล้อเวลาแบบบิตแมป 4 ระดับ 64 ช่องใช้พื้นที่รวม 4 KB เวลาหมดอายุถัดไปคำนวณเพียงครั้งเดียวจากการหมุนบิตแมปและการนับศูนย์ท้าย โดยข้ามช่องว่างทั้งหมด นอกจากนี้ยังมี `TimerSlot` อิสระที่สามารถติดตั้งซ้ำและยกเลิกในที่ได้ `with_tick_ns` สามารถปรับช่วงเวลาเป็น 250 µs หรือ 500 µs โดยโครงสร้าง 4 ระดับ 64 ช่องและการใช้พื้นที่ 4 KB ยังคงเดิม ความยาวช่วงเวลาที่แสดงได้ตลอดรอบจะสั้นลงตามช่วงเวลาที่ปรับ; เวลาหมดอายุระดับย่อยใช้เส้นทางนาโนวินาทีที่แม่นยำ หากยังไม่ถึงเวลาจะไม่เคลื่อนย้ายลิงก์ลิสต์ เมื่อเชื่อมต่อข้ามระดับ ลิงก์ลิสต์ที่หมดอายุทั้งหมดจะถูกจัดสรรใหม่เป็นชุด และภายในช่องเดียวกันยังคงรักษาลำดับ FIFO การยกเลิกเป็นชุดจะคำนวณใหม่เพียงครั้งเดียวหลังจากนำค่าต่ำสุดปัจจุบันออก เพื่อหลีกเลี่ยงการสแกนซ้ำทีละรายการ
- นาฬิกาผนังแบบเฉื่อยและฮุคหลังปลุก: `now_ns` / `now_ms` อ่านค่านาฬิกาแบบมอนอโทนิกที่ผู้ดำเนินการแต่ละรอบแคชไว้ ส่วน `wall_clock_us` / `wall_clock_ms` ใช้การสอบเทียบแบบเฉื่อยเพื่อหลีกเลี่ยงการเรียกใช้ระบบ `clock_gettime` บ่อยครั้ง; `register_wake_hook` อนุญาตให้กลุ่มการเชื่อมต่อหรือเครื่องจักรสถานะลงทะเบียนฟังก์ชันเรียกกลับที่ใช้ทรัพยากรน้อยหลังจากเคอร์เนลปลุกกลับมาได้ตามรุ่น
- การจัดตารางแบบกลุ่มถ่วงน้ำหนัก: กลุ่มจัดตารางเสริมจะเลือกตามเวลาทำงานเสมือนที่ปรับสเกลแล้วน้อยที่สุด การแปลงส่วนแบ่งเปลี่ยนไปใช้ส่วนกลับแบบจุดตรรกยะที่คำนวณไว้ล่วงหน้า โดยใช้การคูณบวกหนึ่งครั้งและการเลื่อนขวาหนึ่งครั้งเพื่อคิดค่าบริการ โดยไม่ต้องทำการหารจำนวนเต็มอีกต่อไป; การสำรวจแต่ละครั้งจะคิดค่าตามความแตกต่างของนาฬิกาผนัง การคิดค่าครั้งเดียวมีขอบเขตบนเป็นการแบ่งเวลาแบบร่วมมือ เวลาที่เธรดของคอร์ถูกแย่งชิงโดยระบบปฏิบัติการจะไม่ถูกนับเข้ากลุ่มที่ถูกแย่งชิง; การบล็อกจริงภายใน poll ก็จะนับเป็นเพียงการแบ่งเวลาหนึ่งครั้งเช่นกัน เนื่องจากมันใช้คอร์ทั้งหมดเพียงผู้เดียว และงานที่บล็อกควรถูกส่งไปยังกลุ่มสำหรับงานบล็อกอยู่แล้ว; คอร์ที่ไม่เคยใช้กลุ่มเสริมจะข้ามการรีเซ็ตขณะว่างไปโดยสิ้นเชิง
- reclaim หน่วยความจำว่าง: hook reclaim 1 Hz เดินตาม loop; slot table buffer pool หรือ driver ใช้คืน physical memory ว่างได้โดยไร้ dedicated timer task; hook เก็บใน dense slot table แบบมี generation; deregister และ check alive เป็น O(1); beat snapshot reuse buffer เดียวกัน stable runtime ไม่ allocate; idle size class ของ task slot table ก็ต่อ hook 1 Hz นี้ด้วย และนับเวลา reclaim ถัดไปเข้า spin ceiling เฉพาะเมื่อมี cached block จริง
- blocking pool แบบ lazy start: สร้าง worker thread ตัวแรกเมื่อมี blocking task ตัวแรก; thread ว่างเกิน timeout แล้ว self exit; คอร์ที่ไม่ใช้ blocking capability ไม่เหลือ thread; ผลส่งกลับผ่าน lock-free single-value channel; ผู้รอ poll ไม่ lock; cancel และ pool close แปลงเป็น error ชัดเจน
- การปิดแบบมีลำดับ: executor ปิดการปลุกรากก่อน จากนั้นยกเลิกงานที่ active ล้างวงล้อเวลา join เทรดคนงาน และสุดท้ายจึงปล่อย driver การปลุกที่มาสายจะพบเพียงสัญญาณที่ปิดแล้วเท่านั้น
- `no_std` + `alloc` สองแนวทาง: ฟีเจอร์ `std` เริ่มต้นจะ provide นาฬิกาแบบระบบ, thread pool แบบ blocking และการแปลง error จาก standard library; เมื่อปิดฟีเจอร์เริ่มต้นแล้ว เคอร์เนลตัวปรับตาราง, time wheel และ inbox ตั๋วจะคอมไพล์ครบถ้วน โดยสถานะท้องถิ่นเปลี่ยนให้ใช้ interface slot แบบรวมเพียงหนึ่งเดียว แพลตฟอร์ม bare-metal สามารถใช้ `register_bare_tls_hook` ลงทะเบียน callback "หมายเลขคอร์ปัจจุบัน + พอยเนอเรอร์ slot ต่อคอร์" เมื่อไม่ได้ลงทะเบียนจะ fallback ไปยัง static slot ในตัวที่คอร์ 0

## โครงสร้างไฟล์

- `src/lib.rs`: ภาพรวมระดับแพ็กเกจและการส่งออกอินเทอร์เฟซสาธารณะ
- `src/task/`: ส่วนหัวของงาน การนับอ้างอิงแบบออฟเซ็ต เครื่องจักรสถานะ และแฮนเดิลงานดิบ
- `src/slab.rs`: แคชช่องงานตามขนาดสำหรับแต่ละคอร์ การแบ่งหน้าขนาด 16 KiB และการรีไซเคิลระดับหน้า
- `src/tls.rs`: ช่องสถานะเฉพาะคอร์แบบรวมศูนย์ สถานะเฉพาะเธรดโฮสต์ และฟังก์ชันเรียกกลับของช่องแบบ bare-metal
- `src/cold_mutex.rs`: การกีดกันสำหรับเส้นทางที่ไม่บ่อย: `Mutex` ของโฮสต์หรือสปินล็อกหนึ่งไบต์แบบ bare-metal
- `src/portable.rs`: การลดระดับเมื่อเกิดแพนิค การสิ้นสุดเมื่อการนับอ้างอิงล้น และการถอยกลับเมื่อต้องปล่อยทรัพยากร
- `src/waker.rs`: ตารางปลุกสองเส้นทาง ตัวปลุกแบบยืม และกล่องรับตั๋วข้ามคอร์
- `src/queue/`: วงแหวนงานที่พร้อม ลิงก์ลิสต์สำหรับกรณีล้น ขอบเขตการใช้งานแบบร่วมมือ และบริบทของคอร์
- `src/sched/`：time-slice การชิงแบบร่วมมือกับ weighted fair queue（`SchedGroup`、`maybe_yield`、`need_preempt`）。
- `src/timer/`：timer wheel、primitive สำหรับ sleep กับ timeout、การตั้งเวลาแบบ period、`TimerSlot` ที่ reinstall ในตำแหน่งเดิมได้、hook reclamation 1 Hz（`ReclaimSlot`）และ hook หลังตื่น。
- `src/blocking.rs`: กลุ่มเธรดสำหรับงานบล็อกที่สร้างเมื่อจำเป็นและสลายเมื่อว่าง (เฉพาะ `std`)
- `src/blocking_job.rs`：หน่วย type-erasure ของ job แบบ block、ผล single-value slot กับ `BlockingHandle`（เฉพาะ `std`）。
- `src/stack.rs`：การคำนวณ baseline stack ของ worker thread（`worker_stack_byte`，เฉพาะ `std`）。
- `src/exec/`: วงจรของผู้ดำเนินการ นาฬิการะบบ และลำดับการปิด
- `src/step.rs`：สะพานขับเคลื่อน single-step แบบ non-blocking สำหรับ event loop ของ host（`Executor::poll_step`、`StepOutcome`）。
- `src/fast_wake.rs`：edge gating สามสถานะของ core sleep `CoreState` และ wake handle แบบ zero-atomic direct `TaskWakeRef`。
- `src/ui_wake.rs`：สะพาน wake UI ของ host ที่ merge edge ระหว่าง thread `UiWakeBridge`。
- `src/join.rs`: แฮนเดิลสำหรับเชื่อมต่องานและการขยายผลลัพธ์
- `src/comb.rs`: `join`, `try_join`, `select` และ `Either` ที่ไม่มีการจัดสรรหน่วยความจำ
- `src/error.rs`: สาเหตุความล้มเหลวของงาน
- `examples/exec_loop.rs`: ตัวอย่างสมบูรณ์: การสร้างงานย่อย การปล่อยทรัพยากร การกำหนดเวลา การบล็อก และการทำความสะอาดเมื่อปิด

## การใช้งานและ interface

```rust
//! ขับเคลื่อน `Executor` บน deterministic mock backend: spawn ภารกิจ
//! yield แบบ cooperative, รอ sleep, interval และ timeout, offload
//! blocking closure, ติดตั้ง 1 Hz reclaim hook, และสาธิตว่าเมื่อ executor ถูก
//! drop ภารกิจพื้นหลังจะถูกล้าง

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// นับจำนวน reclaim beat ที่ได้รับ
struct TickHook {
  /// จำนวน beat ที่ได้รับ
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ตั้ง flag เมื่อ future ที่ถือมันถูก drop
struct DropProbe {
  /// flag ที่ share กับ main thread
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ค่าที่สาธิตการเก็บ
struct Summary {
  /// output ของภารกิจที่ spawn อ่านผ่าน `JoinResultExt`
  joined: u32,
  /// output ของภารกิจที่ spawn ผ่าน free entry
  nested: u32,
  /// output ของ blocking closure ที่ offload
  offloaded: u32,
  /// จำนวน reclaim beat ที่ได้รับระหว่าง root future sleep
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
    // งานแบบ derived จะ yield สามครั้งก่อนส่งค่าออก
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry ชี้ไปที่ context ที่เธรดนี้เข้า
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure รันนอกคอร์ และส่งผลกลับผ่าน loop
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // หนึ่ง beat ต่อ period จัดการโดย time wheel 4 KB เดียว
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // sleep ชั้นในเกิน deadline ดังนั้น race timeout ก่อน
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // ภารกิจที่ถูก cancel รายงาน cancel ไม่ใช่ค่าคืน
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // เมื่อ mock clock ข้าม period หนึ่งแล้ว 1 Hz hook trigger
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // ภารกิจพื้นหลัง stop ที่นี่; drop executor จะ cancel มัน
    // probe ถูก capture โดย future ดังนั้น ภารกิจที่ไม่ถูก poll ก็ยัง drop มัน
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

ดูการสาธิตแบบครบถ้วนที่ `examples/exec_loop.rs` ทำงานบน backend ทดสอบแบบ deterministic

## Interface

### Executor

`Executor<D, C = SystemClock>` ใน `std` จะผูกกับ system clock โดย default、รวม core context เดียวกับ driver เดียวเข้าด้วยกัน；สำหรับ bare-metal `not(feature = "std")` ไม่มี system clock ดังนั้น `Executor<D, C>` ต้องระบุ clock type อย่างชัดเจน。Implementation generic ฉบับเดียวรองรับทั้งสอง build、ลูปและการปิดตามลำดับเขียนเพียงครั้งเดียว。

- `new`、`with_tick_ns`、`with_driver_clock`、`with_clock`、`with_clock_and_tick_ns`：สร้างด้วย system clock（default หรือ tick ที่กำหนด）、clock ของ driver ตัวเอง หรือ clock ใด ๆ；`new` และ `with_tick_ns` ใช้ได้เฉพาะใน `std` เท่านั้น。
- `driver`、`ctx`、`local_wake`、`enter`、`core_state`：ดึง driver、core context、handle wake ในลูป、เข้า context、หรืออ่าน edge gating ของ `CoreState` สำหรับ core นั้น。
- `spawn`、`spawn_in`、`set_group_share`、`group_share`：สร้าง task ใน default group หรือ `SchedGroup` ที่กำหนด、และตั้งค่าหรืออ่าน share ของกลุ่ม。
- `spawn_blocking`、`set_blocking_cfg`：ส่ง closure แบบ block、ตั้งค่า config ก่อนสร้าง pool；ทั้งสองมีเฉพาะใน `std` เท่านั้น。
- `set_poll_budget`、`poll_budget`、`set_backoff_from_profile`：ติดตั้งหรืออ่าน poll budget；`PollBudget` แบ่งเป็น budget สำหรับ task แบบร่วมมือกับ budget busy-poll ใน user-space、`from_mode` แมป `PollMode::BusyPoll` เป็น spin window ที่ไม่เกิน `MAX_BUSY_POLL_US`（50 µs）、waiting strategy อื่น ๆ ใช้นิยาม interrupt budget；`set_backoff_from_profile` เขียนค่า spin และ yield depth ของ hardware profile เข้า global backoff config。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`：เพิ่ม/ลบ hook reclamation 1 Hz หรือ callback wake ที่ trigger หลัง block-wait กลับมา。
- `set_ui_wake`、`clear_ui_wake`：ติดตั้งหรือถอน `UiWakeBridge`、merge trigger event loop ของ host UI เมื่อมี wake จาก remote และ auto-reinstall edge latch ทุกครั้งที่เริ่ม `poll_step`。
- `block_on`: ขับ root future; แต่ละรอบล้าง cross-core ticket ก่อน เลื่อน time wheel กับ reclaim beat แล้วขับ cooperative budget หนึ่งรอบ; fast path คอร์เดียวเข้ารอบถัดไปทันทีเมื่อ local queue pending ticket หรือ root wake ยังมีงาน; รอเมื่อทั้งสามว่าง; ไม่มี timer และ driver `has_dirty_reclaim()` เป็น false แล้วส่ง `None` รอ block ไม่จำกัด; ไม่อย่างนั้น bounded wait ตาม nearest deadline; เช็ค empty queue ท้องถิ่นอ่าน length count เท่านั้น ไม่สแกน ready ring; รอบที่ time wheel ไม่มี deadline ไม่มี reclaim hook และ driver ไม่ dirty ข้ามการอ่านนาฬิกา ค่าคงที่ตำแหน่งเลื่อนครั้งหลัง; relative deadline กับ periodic beat ที่ติดทีหลัง refresh ค่าเดิมด้วยนาฬิกา ก่อน resolve เป็น absolute time; re-enter ใน future ที่ driver ตัวเองจะ error ทันที
- `poll_step`：ขับเคลื่อนรอบ local budget แบบ non-blocking、เก็บเกี่ยว I/O ใช้ `Duration::ZERO` อย่างเคร่งครัดโดยไม่ block thread ที่เรียก、คืน `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` ให้ event loop ของ host UI จัดการ scheduling ครั้งถัดไป。
- implement `Clock` และ `LocalSpawn`; destructor ปิดสัญญาณ, ยกเลิกงาน, join เทรดคนงาน และปล่อย driver ตามลำดับคงที่

`SystemClock` ใช้ `Instant` เป็น origin ค่าเป็น monotonic นาโนวินาที ตัด system sleep time มีเฉพาะ `std`; bare-metal ผู้เรียกส่ง `Clock` ของตัวเองผ่าน `with_clock`

### Core Context และ Task

`CoreContext` ครอบครองคิวพร้อมใช้, ตารางงาน active, วงล้อเวลา, inbox ticket ข้าม core และพูลบล็อก

- `new`, `with_now_ns`: สร้างจากศูนย์หรือจากค่าอ่านที่กำหนด
- `enter`：เข้า context จนกว่า `CoreGuard` จะ destruct；`spawn` และ `spawn_in` สร้าง task ใน default group หรือ group ที่กำหนด；`set_group_share` และ `group_share` อ่าน/เขียน share ของกลุ่ม。
- `drive_budget`, `drive_until_idle`, `drain_remote`: ทำงาน budget หนึ่งรอบ, ทำงานจน idle, หรือจัดการเฉพาะ ticket แบบ remote
- `advance_time`、`now_ns`、`now_ms`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：ขับเคลื่อนและอ่าน timeline；`next_deadline_ns` อ่าน cache ที่ refresh ทุกครั้งที่ mount、unmount และ advance、ตัวอ่านเองไม่ borrow จาก timer wheel。
- `next_slab_reclaim_ns`：beat 1 Hz ถัดไปสำหรับ reclaim ของ task slot ที่ idle、คืนค่าเฉพาะเมื่อมี cached block；ถ้า reading ถึง `u64::MAX` แล้วเพิ่มอีก beat หนึ่ง overflow คืน `None`。
- `register_reclaim`、`unregister_reclaim`、`register_wake_hook`、`unregister_wake_hook`、`set_remote_wake`、`has_active`、`has_queued`、`wake_sink`、`shutdown_active`；`wall_clock_us`、`wall_clock_ms`、`set_wall_clock_us`、`set_clock_anchor`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool` มีเฉพาะใน `std` เท่านั้น。

คิวงานที่พร้อมขับเคลื่อนโดย `CoreContext::drive_budget` และ `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` และ `clear` เป็นรายละเอียดโครงสร้างภายในของ crate `drive_budget` คืนค่า `DriveStat { polled, has_more }` `COOP_BUDGET` เป็นขอบเขตการใช้งานแบบร่วมมือที่เปิดเผย; ความจุของวงแหวน ขีดจำกัดการดึงแบบ LIFO ต่อเนื่อง และรูปทรงคงที่ล้วนเป็นค่าคงที่โครงสร้างภายในของ crate ไม่ได้ถูกกำหนดชื่อจากภายนอก

- Free entry：`spawn_local`、`try_spawn_local`、`spawn_local_in`、`try_spawn_local_in`、`sched_group`、`set_group_share`、`try_set_group_share`、`group_share`、`try_group_share` สร้าง task และ query/ปรับ group weight สำหรับ context ที่ currently entered。
- การสละเวลาแบบร่วมมือและการแย่งสิทธิ์: `yield_now` จะคืนค่า `YieldNow` เพื่อสละเวลาหนึ่งครั้งแล้วส่งการจัดลำดับใหม่ให้ฝั่ง FIFO; `maybe_yield` จะคืนค่า `MaybeYield` ซึ่งจะสละเวลาเฉพาะเมื่อช่วงเวลาของเธรดหมดลง; `need_preempt`, `preempt_slice_ns` และ `set_preempt_slice_ns` ใช้อ่านและกำหนดค่าช่วงเวลาแบบร่วมมือของแต่ละคอร์ (ค่าเริ่มต้นคือ `DEFAULT_PREEMPT_SLICE_NS`)
- กลุ่มการจัดลำดับแบบถ่วงน้ำหนัก: `SchedGroup` (ประกอบด้วย `DEFAULT`, `from_raw`, `as_u8`, `index`) ใช้ระบุหมายเลขกลุ่ม โดยมีขีดจำกัดสูงสุดที่ `MAX_SCHED_GROUP` และมีน้ำหนักเริ่มต้นที่ `DEFAULT_SHARE`
- ตัวประกอบที่ไม่มีการจัดสรรหน่วยความจำ: `join`, `try_join`, `select` และ `Either` จะทำการโพลล์แบบขนานหรือแข่งขันกันบนสแต็กของฝั่งผู้เรียกใช้ด้วยจำนวนอาร์กิวเมนต์คงที่
- แฮนเดิลของงาน: `RawTask` ให้บริการจัดลำดับ ยกเลิก ปลุก และเชื่อมต่อในระดับงาน; `TaskSched` คือสัญญาของตัวจัดลำดับที่มาพร้อมกับงาน; `TaskHdr` คือส่วนหัวของงานขนาด 56 ไบต์คงที่; `current_owner_id` จะคืนค่าหมายเลขเจ้าของของเธรดปัจจุบัน

join task ที่รอ `JoinHandle<T>` ถูก schedule ไป FIFO end ไม่ใช่ nearest wake slot: peer tasks ที่เพิ่งเสร็จมักจบใน round เดียวกัน รันท่า join ก่อนทำให้ block อีก; `JoinHandle<T>` implement `Future<Output = ExecResult<T>>`, ใน `std` alias นี้คือ `io::Result<T>`, bare-metal เป็น allocation-agnostic `hio_trait::IoResult<T>`; มี `is_finished` `cancel` `detach` และ `abort`; `JoinResultExt` ให้ `exec_error` `is_cancelled` `is_panicked` และ `unwrap_or_cancel` บน result, แยก cancel กับ panic ได้

### การตั้งเวลา

`TimerWheel` คือวงล้อเวลาแบบบิตแมป 4 ระดับ `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ครอบคลุมการติดตั้ง การยกเลิก การเลื่อนเวลา และการตรวจสอบ; `SLOT_CNT` และ `WHEEL_SPAN` เป็นค่าคงที่โครงสร้างภายในของ crate `NS_PER_TICK` เป็นช่วงเวลาเริ่มต้นที่เปิดเผย ส่วน `NS_PER_TICK_NZ` เป็นรูปแบบ `NonZeroU64` ที่ตัวสร้างช่วงเวลาใช้; `tick_ns` และ `span_ns` รายงานช่วงเวลาที่ทำงานและความยาวสูงสุดที่สามารถแสดงได้ `WHEEL_SPAN` นับเป็นจำนวนช่วงเวลาเสมอ (2²⁴ ติ๊ก) ดังนั้น `span_ns = WHEEL_SPAN × tick_ns`: ค่าเริ่มต้น 1 ms อยู่ที่ประมาณ 4.7 ชั่วโมง, 250 µs ประมาณ 70 นาที, 125 µs ประมาณ 35 นาที

`sleep` และ `sleep_until` จะคืนค่า `Sleep` ที่มี `TimerNode` ฝังอยู่โดยไม่มีการจัดสรรหน่วยความจำ; โหนดจะถูกกำหนดค่าเริ่มต้น ณ ที่ทันทีเมื่อทำการโพลล์ครั้งแรก ดังนั้น future ชั้นในจึงพร้อมใช้งานแล้ว; `Timeout` ที่ไม่เคยทำการโพลล์จะเขียนเพียงคำอธิบายเวลาหมดอายุเท่านั้นโดยไม่สร้างโหนด; `node` จะคืนค่า `None` ก่อนการโพลล์ครั้งแรก; `timeout` และ `timeout_at` จะคืนค่า `Timeout<F>` และรายงานการหมดเวลาเป็น `Elapsed`; `interval` จะคืนค่า `Interval` ซึ่ง `tick` จะเดินหน้าตามรอบและข้ามช่วงเวลาที่คั่งค้าง; `Deadline` รับค่า `Instant` (เฉพาะ `std`) หรือค่าในหน่วยนาโนวินาที; `TimerSlot` คือช่องจัดเวลาที่นำกลับมาใช้ใหม่ได้ ซึ่งสามารถ `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` และ `poll_elapsed` ซ้ำๆ ณ ที่ได้เลย และการตั้งค่าใหม่ด้วยเวลาหมดอายุเดิมจะเป็นการดำเนินการที่ไม่มีผลใดๆ

`now_ns`, `now_ms`, `try_now_ns` และ `try_now_ms` ใช้อ่านค่านาฬิกาแบบโมโนโทนิกเมื่อเข้าสู่คอนเท็กซ์ปัจจุบัน; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` และ `try_set_wall_clock_us` (เฉพาะ `std`) ใช้อ่าน-เขียนค่านาฬิกา Unix แบบ wall clock ที่ปรับเทียบแบบ lazy

`register_reclaim`, `try_register_reclaim` และ `unregister_reclaim` ใช้จัดการฮุกการกู้คืนความจุ 1 Hz เมื่อเข้าสู่คอนเท็กซ์ โดยมีรอบการทำงานที่ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` จะรายงานจำนวนโหนดที่ถูกกระตุ้นและจำนวนฮุกที่ดำเนินการในหนึ่งรอบการเดินหน้า; `ReclaimId` บันทึกคอนเท็กซ์เจ้าของและคีย์ช่องพร้อมรุ่นย่อย และเป็นประเภท `!Send`; `ReclaimSlot` จะจัดการการลงทะเบียนและการยกเลิกที่เป็น idempotent ด้วย RAII ภายในโครงสร้างโฮสต์; `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` และ `WakeHookId` ใช้จัดการคอลแบ็กที่มีค่าใช้จ่ายต่ำซึ่งจะทำงานทันทีหลังจากที่เคอร์เนลกลับคืนจากการบล็อก

`WeakReclaim<T>` ลด `Rc<T>` ลงเป็น weak reference แล้วลงทะเบียน คาBreclaim ไม่ยืดอายุ owner: ทุกคาบพยายาม upgrade เพียงครั้งเดียว เมื่อ owner ถูกปล่อยแล้วจะกลายเป็น no-op ทั้ง `is_alive` และ `has_reclaim` คืนค่า `false` loop ว่างจึง park ไม่จำกัดตามนี้ `new` ครอบ owner, `is_alive` เช็คความเป็นอยู่ตรง ๆ

เมื่อนาฬิกาเดินหน้าไปถึง `u64::MAX` แล้ว จะไม่มีช่วงเวลาถัดไป: การสอบถามเวลาหมดอายุเพื่อกู้คืนจะคืนค่า `None` และการกระตุ้นก็จะถูกจัดการเสมือนว่าไม่มีเวลาหมดอายุ วงจรจะไม่หมุนวนโดยไม่มีการหมดเวลา และฮุกจะไม่ถูกเรียกซ้ำในแต่ละรอบ

### พูลบล็อก

blocking pool ทั้งหมดอยู่ภายใต้ `std` feature; `BlockingPool` สร้าง worker thread ตัวแรกเมื่อ `spawn` ครั้งแรก; thread ว่างเกิน `idle_timeout` แล้ว self exit

- `new(cfg)`、`with_wake(cfg, wake)`: สร้าง pool ตาม config, หลังมาพร้อม loop wake source
- `spawn`: ส่ง closure และคืนค่า `BlockingHandle<R>`
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ตรวจสอบตัวนับหรือปิดพูล
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ขีดจำกัดเริ่มต้นคือ `DEFAULT_MAX_THREAD` และค่าหมดเวลาขณะว่างเริ่มต้นคือ `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` คือฮุกที่จะทำงานหนึ่งครั้งก่อนงานแรกของแต่ละเธรดทำงาน โดยค่าเริ่มต้นไม่มีการดำเนินการใดๆ แพลตฟอร์มสามารถใช้สิ่งนี้เพื่อกำหนดการจับคู่คอร์ที่ประหยัดพลังงานหรือ QoS เบื้องหลังได้
- `BlockingHandle` implement `Future<Output = io::Result<R>>` ให้ `is_finished`, `cancel` และ `abort`, การทิ้ง handle เท่ากับยกเลิกงาน
- `spawn_blocking`, `try_spawn_blocking` และ `worker_stack_byte`: ใช้ส่ง closure ไปยังคอนเท็กซ์ที่กำลังดำเนินการอยู่ หรือคำนวณขนาดสแต็กขั้นต่ำของเธรดทำงาน (อย่างน้อย 8 MiB ตามค่า `RUST_MIN_STACK`)

### การปลุกข้าม core และ Error

- `WakeDrainQueue` และ `WakeReturn`: `WakeDrainQueue` คือกล่องรับตั๋วฝั่งเธรดเจ้าของ และ `set_remote_wake` จะติดตั้งแหล่งที่มาของการปลุกแบบวนซ้ำ; `WakeReturn` คือแฮนเดิลผู้ผลิตที่ส่งไปยังเธรดปลายทาง ตั๋วข้ามคอร์จะถูกส่งตรงไปยังพอยน์เตอร์กล่องรับที่บันทึกไว้ในงาน โดยไม่ผ่านตารางลงทะเบียนใดๆ และไม่มีการล็อก; กล่องรับจะถูกนำกลับมาใช้ใหม่ตามรุ่นย่อย ตั๋วที่รุ่นย่อยไม่ตรงกันจะถูกส่งกลับไปยังผู้ส่งตามเดิม และเมื่อคอนเท็กซ์ถูกทำลาย ตั๋วจะกลับไปยังพูลที่นำกลับมาใช้ใหม่ภายในโปรเซส
- `CoreState` และ `TaskWakeRef`: `CoreState` ห่อหุ้มการควบคุมขอบเขตการนอนข้ามเธรด และให้ค่าคงที่สถานะสี่ค่าคือ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` และ `CORE_PENDING`; `TaskWakeRef` คือแฮนเดิลปลุกแบบเชื่อมต่อตรงขนาด 8 ไบต์ที่ไม่ต้องใช้อะตอมิก ซึ่งการสร้าง การปลุก และการปล่อยทรัพยากรบนเธรดเจ้าของล้วนเป็นการดำเนินการแบบ zero-atomic
- `UiWakeBridge`: รวมสัญญาณการปลุกข้ามเธรดโดยอาศัย `UiWakeAdapter` ของแพลตฟอร์ม โดยมีฟังก์ชัน `new`, `adapter`, `is_armed` และ `rearm_latch`
- `BareCoreTlsSlot` และ `register_bare_tls_hook`: มีให้ใช้งานเฉพาะเมื่อ `not(feature = "std")` เท่านั้น ใช้สำหรับเผยแพร่ช่องคงที่และคอลแบ็กของแต่ละคอร์บนแพลตฟอร์มแบบ bare-metal
- `ExecError`: แยกแยะระหว่างการยกเลิกงาน, การล่มสลายของงาน, การขาดตัวดำเนินการ และการปิดตัวดำเนินการ; ภายใต้ `std` จะแปลงเป็น `std::io::Error` ส่วนในสภาพแวดล้อมแบบ bare-metal จะแปลงเป็น `hio_trait::IoError` พร้อมเข้ารหัสสาเหตุเฉพาะลงในฟิลด์รหัสระบบดั้งเดิม ด้วยเหตุนี้ `JoinResultExt` จึงยังคงสามารถแยกแยะระหว่างการยกเลิกและการล่มสลายได้ `TaskWakeRef` ยังคงใช้แฮนเดิลแบบอะตอมมิกขนาด 8 ไบต์ที่เป็นศูนย์ ส่วน `TaskHdr` ยังคงใช้ขนาด 56 ไบต์ โดยทั้งสองถูกล็อกขนาดไว้ด้วย `assert_size!` ในขั้นตอนคอมไพล์

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
