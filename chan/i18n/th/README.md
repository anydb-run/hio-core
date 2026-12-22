# hio_chan

ไลบรารีช่องของ hio: แกนคิวไร้ล็อกชุดเดียวกันให้ทั้งจุดต่อแบบบล็อกและจุดต่อแบบอสังโครน

ชนิดสถิตถูกกำหนดเมื่อสร้างช่อง จุดต่อสลับทิศทางได้แบบ zero-copy โหนดรอสำหรับ suspend และ wake ถูกตรึงไว้ที่ future หรือเฟรมสแต็กของฝ่ายเรียก การส่ง/รับปกติไม่จัดสรรหน่วยความจำฮีป

## การทดสอบประสิทธิภาพ

${ ./bench.md }

## จุดเด่นหลัก

- โหนดรอตรึงสแต็ก: `SingleWait` ฝังอยู่ในแกนช่อง `WaitNode` ทำหน้าที่เป็นฟิลด์ของ `RecvFut` และ `SendFut` โดยตรง การหยุดพักแบบอสังโครนและการหยุดพักแบบบล็อกใช้สถานะเครื่องเดียวกัน เส้นทางการรอสั่งกล่อง (box) ไม่
- ชนิดสถิต: `spsc`, `mpsc`, `mpmc` เลือกการดำเนินงานคิว ระดับความจุผู้ผลิต/ผู้บริโภค และตารางลงทะเบียนรอในช่วงคอมไพล; `Single` กับ `Multi` บ่งบอกว่า handle ทำการ clone และแบ่งปันข้าม thread ได้หรือไม่
- การติดต่อระหว่างจุดต่อแบบบล็อกกับแบบอสังโครน: รูปแบบการประกอบทั้งสี่ครอบคลุมการส่ง/รับแบบบล็อก, แบบอสังโครน และแบบผสม; `into_async` และ `into_blocking` ส่งถ่ายกรรมสิทธิ์แกนโดยตรงโดยไม่คัดลอกข้อมูล
- ช่องแบบครั้งเดียวด้วย atomic read-modify-write ครั้งเดียว: `oneshot` ใช้ธงออกจากของฝ่ายส่งและฝ่ายรับเพื่อกำหนดกรรมสิทธิ์ของแกน รอบที่เสร็จแล้วไม่มี atomic op ทางฝั่งรับ; `OneshotPool` ใช้น้องแกนซ้ำเพื่อหลีกเลี่ยงการจัดสรรซ้ำ
- การแพร่ปิด: `NullQueue` ไม่นำพาสองสาร แพร่เฉพาะว่าผู้ส่งทั้งหมดปิดแล้ว; `CloseHandle` ทำการ clone ได้ ปลุกฝ่ายรับเมื่อ handle สุดท้ายถูกปลดปล่อยหรือเรียก `close` แบบชัดแจ้ง
- กลุ่มรอแบบกะทัดรัด: `WaitGroup` ปั่นอัด bit รอ จำนวน guard และตัวนับผู้ถือรวมเป็นคำ atomic 64 บิตเดียว `guard` และการทำลาย guard แต่ละครั้งทำ atomic update หนึ่งครั้ง; `InlineWaitGroup` ฝังตรงในโครงสร้างได้
- พรัมิทีการเลือกเส้นทาง: `Select` ใช้บิตแมปลงทะเบียนเหตุการณ์การมาถึงของช่องสัญญาณสูงสุด 64 ช่อง เมื่อเกินจำนวนนี้ให้เชื่อมต่อคำเกินขนาดตามความต้องการ รองรับทั้งการรอแบบบล็อกและแบบอสังโครโนส; เมื่อสล็อตที่ใช้งานอยู่มีชนิดเดียวกัน การสแกนครบรอบจะเสร็จสิ้นภายในฟังก์ชันโมโนมอร์ฟิก `TypedSelect` ยึดล็อกชนิดปลายทางรับในลายเซ็น โดยที่ runtime จะใช้การเลือกเส้นทางแบบหมุนรอบเดียวกันของ `Select` ใช้เพียงพารามิเตอร์ชนิดปฏิเสธปลายทางรับชนิดต่างที่ compile-time; `Multiplex` ระบายช่องสัญญาณแบบมีโครงสร้างเดียวกันตามน้ำหนักต่อช่อง.
- ช่องภายใน thread เดียว: `*_local_async` คืนค่าจุดต่อ `!Send` คอมไพลเลอร์รับประกันว่าทั้งสองฝั่งอยู่ thread เดียวกัน แกนจึงปิด fence ปลุกข้าม core ทั้งหมด
- เลือกโปรโตคอลปลุกตามแพลตฟอร์มและความจุ: ขณะสร้างเอนด์พอยต์ข้ามเธรดจะกำหนดโปรโตคอลจาก `barrier::light_barrier_free()` และความจุ โดย Linux ลงทะเบียน `membarrier` เพื่อเร่งความเร็ว ส่วน Windows ที่เอนด์พอยต์ความจุสูงและแบบไม่จำกัดจะใช้โปรโตคอลแบบไม่สมมาตร "ฮอตพาธไม่มีเฟนซ์ฮาร์ดแวร์ + รีเฟรชระดับโพรเซสครั้งเดียวที่ด้านหยุดนิ่ง" ส่วนความจุน้อย (`cap <= ASYNC_SC_MAX_BOUND` คือ 256) และแพลตฟอร์มอื่นคงใช้ SC แบบสมมาตร ดู `shared::async_sc_bounded`
- การรวม runtime แบบเลือกได้: เปิด `rt` แล้ว การปลุกภายใน core เดียว enqueue ด้วย LIFO แบบ atomic ศูนย์, timeout ใช้ timer wheel 4KB ซ้ำ, และ hook 1Hz เก็บ block ว่างของคิวแบบ segment

## Feature gate

- การคอมไพล์ค่าเริ่มต้น (ไม่มีฟีเจอร์): ช่องทาง, เอนด์พอยต์แบบบล็อกและอะซิงโครนัส, การเลือกเส้นทาง, กลุ่มรอ, ช่องทางแบบใช้ครั้งเดียว และการบรอดแคสต์ตอนปิด
- `rt` (ไม่ใช่ค่าเริ่มต้น): นำเข้า [hio_exec](https://docs.rs/hio_exec); เพิ่ม `send_timeout` และ `recv_timeout` สำหรับเอนด์พอยต์อะซิงโครนัส รวมถึง `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` และเกตปลุก UI
- `spin-stats` (ไม่ใช่ค่าเริ่มต้น): ตัวนับตัวเลือกระดับเธรด (`spin_stat::Stats`, `take` และ `record_*`) พร้อมส่งต่อ `hio_queue/spin-stats` โดยตัวเลือกเส้นทางจะบันทึกจำนวนครั้งที่ตรวจจับสล็อตแยกตามเธรด; เมื่อปิดค่าเริ่มต้นค่าใช้จ่ายในการนับเป็นศูนย์

โมดูล `rt` โดยตัวมันเองเป็น `pub(crate)` ไม่เปิดเผยต่อภายนอก; เมื่อเปิดใช้จะส่งออก `TrimSpare` ผ่านรากของ crate เท่านั้น ส่วน UI wake gate ส่งออกผ่านโมดูล `ui_wake` และ `ChanUiGate`

จุดต่ออสังโครนไม่ขึ้นกับ `rt`: `send`, `recv` สร้าง future แบบไม่ boxing, `send_with_timer`, `recv_with_timer` รับ future วัดเวลาใดก็ได้

## โครงสร้างไฟล์

- `src/lib.rs`: การประกาศโมดูล, re-export ประเภทจุดต่อและ error, และ trait ร่วม `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`
- `src/error.rs`: ประเภท error ของการดำเนินงานช่องและ timeout
- `src/block_tx.rs`: ฝั่งส่งแบบบล็อก `Tx`, `MTx` และ `WeakTx`
- `src/block_rx.rs`: ฝั่งรับแบบบล็อก `Rx`, `MRx`, `WeakRx` และ iterator view
- `src/async_tx.rs`: ฝั่งส่งอสังโครน `AsyncTx`, `MAsyncTx` และ future ส่งแบบไม่ boxing `SendFut`
- `src/async_rx.rs`: ฝั่งร้อสังโครน `AsyncRx`, `MAsyncRx` และ future รับแบบไม่ boxing `RecvFut`
- `src/local.rs`: จุดต่อ thread เดียว `LocalTx`, `LocalRx` และ future `!Send` คือ `LocalSendFut`, `LocalRecvFut`
- `src/spsc.rs`: คอนสตรักเตอร์ single-producer single-consumer พร้อม alias ชนิด `Ring`, `One`, `Seg`
- `src/mpsc.rs`: คอนสตรัคเตอร์แบบผู้ผลิตหลายราย-ผู้บริโภคหนึ่งราย พร้อมอักษรย่อประเภท `Ring`, `One`, `Seg`, `SegFifo`, `Null`
- `src/mpmc.rs`: คอนสตรัคเตอร์แบบผู้ผลิตหลายราย-ผู้บริโภคหลายราย พร้อมอักษรย่อประเภท `Ring`, `One`, `Seg`, `SegFifo`, `Null`
- `src/flavor.rs`: คำนิยามชนิดสถิต `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`
- `src/shared.rs`: แกน `ChanShared` ใช้ cache line 128 ไบต์แยกคิวและ ref count แบบ cold ออกจากกัน
- `src/wait/`: registry การรอ `WaitReg` โหนดบล็อก `BlockNode` โหนด async ที่ตรึงไว้ในอนาคตได้ `WaitNode` และ `SingleWait` แบบ inline
- `src/wait_multi.rs`: ตารางลงทะเบียนรอแบบ multi-waiter `MultiWait`
- `src/select/`: `Select`, `SelectMode`, `SelectToken` และ `SelectRx` รวมจุดเข้าแบบ async และ implementation ของสล็อต
- `src/typed.rs`: เปลือกชนิดแบบเดียวกันของ `Select` คือ `TypedSelect` และ `TypedToken` ใช้พารามิเตอร์ชนิดยึดล็อกปลายทางรับที่ compile-time.
- `src/sel_state.rs`: บิตแมปก่อนรับแบบไร้ล็อกและสถานะรอที่ `Select` กับ `Multiplex` ใช้ร่วมกัน
- `src/mux.rs`: `Multiplex` ระบายแบบ batch ถ่วงน้ำหนัก, `Mux` และ `DEFAULT_WEIGHT`
- `src/oneshot.rs`: ช่องครั้งเดียว `OneshotTx`, `OneshotRx` และ pool แกน `OneshotPool`
- `src/null.rs`: คิวแพร่ปิดแบบ zero-buffer `NullQueue` และ `CloseHandle`
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` และ `WaitGuard`
- `src/stream.rs`: หมายเหตุสำหรับ timer race และสถานะ poll ที่นำกลับมาใช้ใหม่ของ `AsyncStream`, `AsyncSink`
- `src/rt.rs`: โมดูล private ภายใต้ feature `rt` ให้ `TrimSpare` และ hook กู้คืนบล็อกว่าง ส่งออก `TrimSpare` ผ่านรากของ crate เท่านั้น
- `src/ui_wake.rs`: เกตปลุก UI ฝั่งเดียว `ChanUiGate` ภายใต้ฟีเจอร์ `rt` โดยนำ `SleepGate` ของ [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) กลับมาใช้ใหม่。
- `src/spin_stat.rs`: โมดูลนับตัวเลือกระดับเธรดภายใต้ฟีเจอร์ `spin-stats` (`Stats`, `take` และ `record_*`)
- `examples/basic.rs`: เดโมครบวงจรของ routing แบบบล็อกและการเปลี่ยนบล็อกเป็นอสังโครน
- `examples/typed_select.rs`: เดโม routing แบบบล็อกของ `TypedSelect` สำหรับช่องชนิดเดียวกัน
- `examples/mem_audit.rs`: คำนวณหน่วยความจำค้างของช่องว่าง รายงาน event การจัดสรรสามส่วน: หลังสร้าง, หลังส่งครั้งเดียว, และหลังระบาย

## การใช้งานและอินเทอร์เฟซ

ตัวอย่างครบถ้วนด้านล่างตรงกับ `examples/basic.rs`:

```rust
//! เดโม hio_chan ผสมบล็อก-อสังโครน, Select routing และ timeout แบบ rt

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
  // 1. MPSC แบบบล็อกและ Select หลายช่องข้าม thread ระดับ OS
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

  // 2. ผู้ผลิตบล็อก -> ฝั่งร้อสังโครน hio_exec พร้อม timer wheel 4KB timeout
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

เดโมแสดงผลสองบรรทัด: `blocking select received: ["alpha", "beta"]` (ลำดับขึ้นกับ thread ผู้ผลิตสองตัว) และ `hybrid async value: 42` ส่วนที่สองต้องเปิด feature `rt`

### คอนสตรักเตอร์

`hio_chan::spsc`, `mpsc`, `mpmc` export ฟังก์ชันต่อไปนี้:

- `bounded_block(cap)`: วงจำกัด ฝั่งส่งบล็อกและฝั่งรับบล็อก
- `bounded_async(cap)`: วงจำกัด ฝั่งส่งอสังโครนและฝั่งร้อสังโครน
- `bounded_block_async(cap)`: วงจำกัด ฝั่งส่งบล็อกและฝั่งร้อสังโครน
- `bounded_async_block(cap)`: วงจำกัด ฝั่งส่งอสังโครนและฝั่งรับบล็อก
- `one_block()`, `one_async()`: คิว hand-off ขนาด 1
- `unbounded_block()`, `unbounded_async()`: คิว segment แบบไม่จำกัด
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: ตัวแปร FIFO ทั่วโลกของคิว segment ไม่จำกัด (`SegFifo`) ใช้ ticket number รับรองลำดับการรับข้ามผู้ผลิตทั้งหมด รวมถึงหลังย้าย handle ข้าม thread โดยแลกกับการที่ multi-producer แชร์ ticket line เดียว `mpmc` และ `mpsc` ล้วนให้
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: ช่อง thread เดียวของ `spsc` กับ `mpsc` คืนค่า `LocalTx` และ `LocalRx`
- `mpsc` และ `mpmc` มี `null_block()`, `null_async()` เพิ่มเติม: ช่องแพร่ปิด คืนค่า `CloseHandle` และฝั่งรับ
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` และ `new::<F, S, R>()`: สร้าง endpoint จาก `Flavor` ที่กำหนดเอง; `build_sc` บังคับโปรโตคอลการปลุกทั้งสองฝั่ง

ตัวสร้างคืนค่า alias ของคู่อินเทอร์เน็ต: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` และ `AsyncBlockPair<F>`; `spsc` และ `mpsc` มี `LocalPair<F>` สำหรับ thread เดียวกันแยกต่างหาก

`Seg` ของ `mpsc::unbounded_block()`, `mpsc::unbounded_async()` และ `mpsc::unbounded_local_async()` เป็นคิวไม่จำกัดที่แยก lane ตาม thread ผู้ผลิต: การส่งภายใน thread ผู้ผลิตเดียวกันเป็น FIFO เคร่งครัด แต่ข้ามผู้ผลิตไม่มี guarantee ลำดับ การแยก lane ขึ้นกับ thread ไม่ใช่ handle การส่ง ดังนั้นเมื่อย้าย `MTx` หรือ `MAsyncTx` ไป thread อื่น ข้อความก่อนหน้าของ handle นั้นอาจถูกรับหลังข้อความที่ thread ใหม่ส่ง หากต้องการรักษาลำดับต่อ handle เดียวหลังย้ายข้าม thread ให้ตรึง handle นั้นส่งใน thread เดียว หรือซิงค์การส่งเอง

หากต้องการลำดับทั่วโลกใช้ `mpsc::unbounded_block_fifo()` หรือ `mpsc::unbounded_async_fifo()` (`SegFifo`): รักรูปแบบ ticket chain เดียว ฝั่งร้อ่านข้อความจากผู้ผลิตทุกตัวตามลำดับที่ส่ง ย้าย handle ข้าม thread ก็ไม่เป็นระเบียบ; แลกกับการที่ multi-producer ทุกข้อความต้อง race ticket cache line เดียวกัน throughput ลดลงตามจำนวนผู้ผลิต หากเน้น throughput และพึ่งลำดับภายใน thread เดียวให้ใช้ `Seg` เดฟอลต์

`Seg` ของ `mpmc::unbounded_block()`, `mpmc::unbounded_async()` แยก lane ตาม thread ผู้ผลิตเช่นกัน: `MpmcSeg` 16 ลูกล้ออิสระแต่ละลูกล้อรองรับ multi-producer multi-consumer ผู้บริโภคสแกนแบบ round-robin ข้ามลูกล้อ ภายใน thread ผู้ผลิตเดียวกันเป็น FIFO ข้ามผู้ผลิตไม่มีลำดับ; ผลการย้าย handle ข้าม thread เหมือน `mpsc` หากต้องการลำดับต่อ handle เดียวข้าม thread หรือลำดับ ticket ทั่วโลกใช้ `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) กลับเป็น `tail`/`head` chain เดียว แลกกับการที่ทุก thread race ticket line เดียว

16 lane ของ `Seg` เดฟอลต์ทั้งสองติดตั้งแบบ on-demand แต่ละ lane แคช spare block 1/2 ช่องว่าง memory ค้าง ~1.2 KB (MPSC) และ 0.9 KB (MPMC) `SegFifo` single lane ~2.0 KB และ 1.4 KB (payload `u64`) Lane ที่ไม่ได้ใช้ไม่จัดสรร message block แต่ละ lane ผู้ผลิตติดตั้ง shell และจัดสรร block แรกเฉพาะครั้งแรกที่ส่ง (ภายใต้ `u64` shell 512 byte, block 2072/1024 byte); ผู้บริโภคสแกนตาม `used` bitmap ผู้ผลิตเดียวที่อยู่ที่ lane เลขสูงก็สำรวจเพียง lane เดียว ช่องมาก thread ส่งน้อยให้ใช้ `Ring` หรือ `SegFifo`

### จุดต่อแบบบล็อก

`Tx` และ `MTx` ให้ `try_send`, `send`, `send_timeout`, `send_batch` และ `send_batch_vec`; `Rx` และ `MRx` ให้ `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`

ทั้งสองฝั่งมี `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` สำหรับ query สถานะ `into_async` เปลี่ยนเป็นจุดต่ออสังโครน `downgrade` ของ `MTx`, `MRx` ได้ `WeakTx`, `WeakRx` weak handle ไม่ยืดอายุช่อง

### จุดต่อแบบอสังโครน

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ให้ `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` รวมถึง `send_with_timer`, `recv_with_timer` เมื่อเปิดใช้ `rt` แล้ว จะมี `send_timeout`, `recv_timeout`, `bind_ui_wake` และ `register_reclaim` เพิ่มเติม การ `downgrade` ของ `MAsyncTx`, `MAsyncRx` จะได้ `WeakAsyncTx`, `WeakAsyncRx` โดย weak handle ไม่ยืดอายุของ channel

`AsyncTx` และ `AsyncRx` ใช้ตารางลงทะเบียนสล็อตรอเพียงหนึ่งเดียว โดย `send`, `recv` และรูปแบบที่มีการจับเวลาจะยืม `&mut self` แบบผูกขาด ดังนั้นเอนด์พอยต์เดียวกันจึงมี future ที่ค้างอยู่ได้เพียงหนึ่งตัวเท่านั้น ส่วน `MAsyncTx` และ `MAsyncRx` ใช้ตารางลงทะเบียนผู้รอหลายคนและยังคงเป็น `&self` จึงสามารถรอพร้อมกันได้。

`AsyncStream` และ `AsyncSink` จะยืม `AsyncRx` และ `AsyncTx` แบบผูกขาดเมื่อสร้าง (ตามลำดับผ่าน `new(&mut rx)` และ `new(&mut tx)`) เพื่อบันทึกสถานะ future ข้ามรอบการตรวจสอบ และให้วงจร select ตรวจสอบการส่งรับซ้ำได้。

### ช่อง thread เดียว

เมื่อใช้ทั้งสองฝั่งใน thread เดียว fence ของโปรโตคอลปลุกเป็นแค่ overhead คอนสตรักเตอร์อย่าง `spsc::bounded_local_async`, `mpsc::bounded_local_async` คืนค่า `LocalTx`, `LocalRx` ที่ `PhantomData<Rc<()>>` ทำให้จุดต่อและ future จาก `send`, `recv` เป็น `!Send` ทั้งหมด คอมไพลเลอร์ปฏิเสธการย้ายข้าม thread แกนจึงข้าม `sc_fence`, `light_barrier` และ fence ฝั่ง park

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// ภายใน thread เดียวส่ง/รับแบบ non-blocking ได้ทันที สลับใช้งานโดยไม่ hang
tx.try_send(1).expect("มีที่ว่าง");
assert_eq!(rx.try_recv().expect("อยู่ในคิวแล้ว"), 1);

// วงเต็มแล้ว send future ลงทะเบียนปลุก รอฝั่งตรงข้ามใน thread เดียว dequeue
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ให้ `try_send`, `send`, `try_send_batch` และการ query สถานะ `LocalRx` ให้ `try_recv`, `recv`, `try_recv_batch` และการ query สถานะ `LocalTx` ของ `mpsc` clone ได้ภายใน thread เดียว `spsc` clone ไม่ได้

เอนด์พอยต์ในเธรดเดียวกันไม่รองรับการส่ง/รับแบบบล็อคกิ้ง、`into_blocking`、แฮนเดิลแบบอ่อน、การลงทะเบียน `Select` และ `register_reclaim`: อินเทอร์เฟซเหล่านี้จะส่งต่อเคอร์เนลให้เธรดอื่นหรือสร้างขอบเขตข้ามเธรด ซึ่งขัดกับเงื่อนไขแบบไม่มีเฟนซ์。

### โปรโตคอลปลุก

เอนด์พอยต์ข้ามเธรดมีเส้นทางปิดแบบ Dekker สองทาง โดยตอนสร้างจะเลือกหนึ่งในสองตามแพลตฟอร์มและความจุ (`shared::async_sc` / `shared::async_sc_bounded`; เอนด์พอยต์แบบบล็อกและเอนด์พอยต์แบบอะซิงโครนัสจะใช้กฎเดียวกัน มีเพียงการสร้างแบบผสมเท่านั้นที่เอนด์พอยต์แบบบล็อกจะถูกกำหนดให้เป็นแบบไม่สมมาตร):

- แบบอสมมาตร: hot path ผู้ผลิตทำแค่ `light_barrier` บน Linux ที่ลงทะเบียน `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (หรือ Windows) มันคือ `compiler_fence` คือ zero hardware fence ต่อข้อความ; ฝั่ง park จ่าย process-level `heavy_barrier` หนึ่งครั้ง (`SYS_membarrier` / `FlushProcessWriteBuffers`)
- แบบสมมาตร SC: ทั้งสองฝั่งทำ `fence(SeqCst)` หนึ่งครั้งระหว่าง publish กับ probe ~7.5 ns ต่อข้อความ แต่ park ไม่ต้อง refresh ระดับ process

สคิมมิ่งแบบไม่สมมาตรช่วยประหยัดเฟนซ์ได้ 2 ตัวต่อเมสซิจ ต้นทุนมีเฉพาะเมื่อหยุดพักจริงเท่านั้น เมื่ออัตราการหยุดพักต่ำ วิธีนี้จะเร็วขึ้น (สถานการณ์ throughput −25% −44%) แต่เมื่อการหยุดพักหนาแน่น กลับด้อยกว่า 1.5–1.6 เท่า (รูปแบบปิงปอง ความจุ 1) ดังนั้นค่าเริ่มต้นของ endpoint แบบมีขอบเขตคือ: `cap <= ASYNC_SC_MAX_BOUND` (256) ใช้ SC ส่วน `cap > 256` กับ endpoint แบบไม่มีขอบเขตใช้โพรโทคอลไม่สมมาตรค่าเริ่มต้นของแพลตฟอร์ม; `Multiplex` จะเลือกฝั่งแต่ละสตรีมตามความจุของตนเอง สถานะ `chan/rt_*_park` มีแถวเปรียบเทียบ `_asym` สถานะ `chan/rt_*_b100` มีแถวเปรียบเทียบ `_sc` และ `./tool/benchGuard.js` ใช้ค่ามัธยฐานของอัตราส่วนเพื่อกำกับทั้งสองด้านของกฎนี้

### Routing

`Select::new(mode)` สร้างตัวเลือก และ `add` จะคืนค่า `Result<usize, SelectError>` ซึ่งหากสำเร็จจะระบุหมายเลขสล็อต; `remove` จะยกเลิกการลงทะเบียน ส่วน `active_cnt` จะนับช่องสัญญาณที่ลงทะเบียนอยู่ เอนด์พอยต์รับเดียวกันสามารถใช้สล็อตได้เพียงหนึ่งสล็อตในตัวเลือก และเอนด์พอยต์รับแบบผู้รอหนึ่งราย (SPSC/MPSC) จะผูกกับตัวเลือกได้เพียงหนึ่งตัวในเวลาเดียวกัน; หากละเมิดข้อจำกัดข้อใดข้อหนึ่ง จะคืนค่า `SelectError::AlreadySelected` โดยที่การผูกเดิมยังคงไม่เปลี่ยนแปลง เอนด์พอยต์รับแบบผู้รอหลายคน (MPMC) สามารถถูกแชร์โดยตัวเลือกหลายตัวได้ ตัวเลือกลงทะเบียนสล็อตได้สูงสุด `sel_state::SLOT_CAP` สล็อต หากเกินกว่านั้น `add` จะคืนค่า `SelectError::Full`; การ `add` ที่ถูกปฏิเสธจะไม่เปลี่ยนแปลงบิตแมปสถานะพร้อม และค่าใช้จ่ายในการลงทะเบียนไม่ขึ้นอยู่กับจำนวนช่องสัญญาณที่ลงทะเบียนไว้แล้ว。

การรอแบบบล็อกใช้ `try_select`, `select`, `select_timeout`; การรอแบบอสังโครนใช้ `select_async`, `select_with_timer`, `select_timeout_async` ใช้ timer wheel ซ้ำภายใต้ `rt` `Rr`, `Rand`, `Bias` ของ `SelectMode` กำหนดลำดับการสแกนเมื่อหลายช่องพร้อมพร้อมกัน

`SelectToken::slot_idx` อ่าน slot index, `recv` ดึงข้อความจากฝั่งรับที่ตรงกัน; token ที่ไม่ได้ consume แล้วถูกทำลายจะปล่อย slot ที่จองไว้

`state` คืนค่า `sel_state::SelState` ที่ตัวเลือกแชร์กับช่องสัญญาณต่าง ๆ; เธรดอื่นสามารถใช้มันเพื่อสังเกตสถานะการรอ (`is_waiting_sc`) ได้ เนื่องจากตัวเลือกเองไม่ได้ทำงานข้ามเธรด。

เมื่อประเภทของฝั่งรับหลายตัวเหมือนกัน สามารถใช้ `TypedSelect` ได้: โดยจะกำหนดประเภทของฝั่งรับไว้ตายตัวในซิกเนเจอร์ ขณะรันไทม์จะทำงานเป็น `Select` แบบ `SelectMode::Rr` ซึ่งสロット, บิตแมป, การสแกนประเภทเดียวกัน และโปรโตคอลปลุกจะเหมือนกันทั้งหมด พารามิเตอร์ประเภทมีหน้าที่เพียงปฏิเสธฝั่งรับที่ต่างประเภทตั้งแต่ตอนคอมไพล์เท่านั้น อินเทอร์เฟซเหมือนกับ `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer` และเมื่อเปิดใช้ `rt` จะมี `select_timeout_async` เพิ่มเติม `TypedToken::slot_idx` ให้หมายเลขส่วน ขณะที่ `recv(&R)` จะดึงข้อความออกมา

เดโมด้านล่างตรงกับ `examples/typed_select.rs`:

```rust
//! สาธิตการใช้ `TypedSelect` ที่มีประเภทคงที่บนช่องสัญญาณประเภทเดียวกัน。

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

`Multiplex::new()` สร้างมัลติเพล็กซ์เลอร์ multi-stream แบบ homomorphic `bounded_tx`, `bounded_tx_with_weight` ต่อฝั่งส่งและคืนค่า `MTx` ระบายแบบบล็อกใช้ `try_recv`, `recv`, `recv_timeout`; ระบายแบบอสังโครนใช้ `recv_async`, `recv_with_timer`, `recv_timeout_async` ใช้ timer wheel ซ้ำใต้ `rt` แต่ละช่องต่อรอบระบายได้สูงสุดตามน้ำหนักข้อความ `DEFAULT_WEIGHT` คือ 128

### ช่องครั้งเดียว

`oneshot::channel()` คืนค่า `(OneshotTx, OneshotRx)` ฝั่งส่ง `send(self, val)` เรียกได้เพียงครั้งเดียว; ฝั่งรับใช้ `try_recv`, `recv`, `recv_timeout` เพื่ออ่านแบบบล็อก หรือใช้ในฐานะ `Future` โดยตรง หรือเรียก `recv_with_timer` เพื่อรอแบบอะซิงโครนัส; เมื่อเปิด `rt` จะมี `recv_timeout_async` และ `bind_ui_wake` ให้ใช้

`OneshotPool::new(cap)` แคชแกนสูงสุด `cap` ตัว `channel()` หยิบใช้และคืนเมื่อเสร็จคำขอถัดไปใช้แกนในแคชก่อน

### การแพร่ปิด

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` คืนค่า `CloseHandle` และฝั่งรับ

`CloseHandle` สามารถโคลนได้ `tx_cnt` คืนค่าจำนวนแฮนเดิลที่เหลืออยู่ และ `close` จะใช้แฮนเดิลปัจจุบันอย่างชัดเจน; `is_closed` ของแฮนเดิลฝั่งส่งจะรายงานว่าเอนด์พอยต์รับทั้งหมดได้ออกจากการทำงานแล้วหรือไม่ เมื่อแฮนเดิลสุดท้ายถูกปล่อย `recv` ของเอนด์พอยต์รับจะคืนค่าข้อผิดพลาดจากการปิด。

### กลุ่มรอ

`WaitGroup::new`, `with_data`, `with_threshold` ใช้สร้างกลุ่มรอ; `guard` สร้าง `WaitGuard` ซึ่งเมื่อถูกทำลายตัวนับจะลดลงหนึ่ง; `set_threshold` ปรับเกณฑ์ปลุกแบบไดนามิก; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` ใช้ตรวจสอบและรอ และเมื่อเปิด `rt` จะมี `bind_ui_wake` เพิ่มเติม

`InlineWaitGroup` กำหนด threshold ด้วย constant generic ให้ `add`、`done`、`done_many`、`cnt`、`is_ready`、`wait`、`wait_timeout` และสามารถ embed อยู่ใน struct ได้。

### การวัดหน่วยความจำ

`examples/mem_audit.rs` ติดตั้ง counting allocator แสดง event การจัดสรรฮีปสามอย่างสำหรับแต่ละช่อง: หลังสร้าง, หลังส่งข้อความเดียว, และ spare block ที่ยังถือหลังระบาย

```sh
cargo run -p hio_chan --example mem_audit
```

ส่วน inline แสดงแยกด้วย `size_of` วงจำกัดและ message block ส่วนใหญ่เป็น heap ส่วน; handle และ lane array ส่วนใหญ่เป็น inline

### การดำเนินงานและ error แบบรวม

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ทำให้โค้ด generic จัดการจุดต่อชนิดเดียวกันแบบรวม

Error แยกตามการดำเนินงาน: `TrySendErr` มี `Full`, `Closed`; `SendErr` หมายความว่าฝั่งรับปิดหมด; `SendTimeoutErr` มี `Timeout`, `Closed`; `TryRecvErr` มี `Empty`, `Closed`; `RecvErr` หมายความว่าฝั่งส่งปิดหมด; `RecvTimeoutErr` มี `Timeout`, `Closed` error ที่ส่งล้มเหลวทั้งหมดเรียก `into_inner` เพื่อกู้ข้อความ

## รายละเอียดการทดสอบประสิทธิภาพ

${ ./bench/detail.md }
