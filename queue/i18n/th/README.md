# hio_queue

คิวแบบไร้กุญแจและหน่วยความจำที่แชร์ข้ามโปรเซสสำหรับรันไทม์ hio ให้อุปโภควงแหวนแบบมีขอบเขต การส่งมอบแบบความจุ 1 คิวแบบแบ่งส่วนที่ไม่มีขอบเขต ตลอดจนวงแหวนและสลับแบบแบ่งหน้าบนการแมปหน่วยความจำที่แชร์ ฝั่งปลุกมีสัญญาณสามสถานะ การถอยหลังที่คำนึงถึงโทโพโลยี การรอที่อยู่ภายในโปรเซส รวมถึงไดรฟ์เวอร์ futex และ wait-on-address ข้ามโปรเซส

ตัวคิวเองใช้เพียงการดำเนินการอะตอมมิกเท่านั้น ส่วนการหยุดและปลุกจะใช้ระบบคอลของแพลตฟอร์ม หากเป็นระบบที่ไม่มีพริมิทีฟการรอที่อยู่จะถอยกลับไปใช้ตารางถังของคอนดิชันแวริเอเบิลภายในโปรเซส วงแหวนภายในโปรเซส คิวแบบช่องเดียว และคิวแบบแบ่งส่วนจะรวมลงสู่อินเทอร์เฟซ `RawQueue` โดยตรรกะตัวเลือกและการรอไม่จำเป็นต้องแยกแยะประเภทของคิวที่ใช้

## การประเมินประสิทธิภาพ

${ ./bench.md }

## คุณสมบัติหลัก

- การแยก cache line: `CachePad` จัดแนวตาม cache line ของสถาปัตยกรรมเป้าหมาย (128 ไบต์สำหรับ x86_64, aarch64, arm64ec และ powerpc64) โดย cursor ของผู้ผลิตและผู้บริโภคอยู่คนละ cache line เพื่อหลีกเลี่ยง false sharing
- ring แบบจำกัดขนาด: อาร์เรย์สล็อตของ `SpscRing`, `MpscRing` และ `MpmcRing` จัดวางตามความจุเชิงตรรกะ โดย ticket จะข้ามตำแหน่งท้ายที่ไม่ได้ใช้ในแต่ละรอบ และผู้ผลิตไม่อ่าน cursor ของผู้บริโภคใน fast path `SpscRing` และ `LazySpscRing` รองรับการ push และ pop เป็นชุด ส่วน `MpscRing` รองรับการ pop เป็นชุด โดย `LazySpscRing` จะไม่จัดสรรหน่วยความจำสำหรับสล็อตก่อนการเขียนครั้งแรก
- การส่งมอบแบบสล็อตเดียว: `OneSpsc` ใช้สล็อตเดียวกับคำสถานะแบบ atomic ส่วน `OneMpsc` และ `OneMpmc` ใช้สองสล็อตกับ ticket โดยมีความจุเชิงตรรกะคงที่ที่ 1 จัดเก็บข้อมูลแบบ inline และไม่จัดสรรหน่วยความจำฮีป
- คิวแบบแบ่งส่วน: `SpscSeg`, `MpscSeg`, `MpmcSeg` ไม่มีขีดจำกัดความจุ ข้อความจะถูกจัดเป็นบล็อก บล็อกที่อ่านแล้วจะถูกส่งไปยังพูลสำรอง และในสภาวะคงที่จะไม่มีการเรียกตัวจัดสรรหน่วยความจำซ้ำๆ

  แต่ละช่องในบล็อกมีสถานะ `WRITE`, `READ`, `DESTROY` โดยผู้อ่านรายสุดท้ายจะเป็นผู้คืนค่าบล็อกทั้งหมด

  ผู้ผลิตใช้ CAS เพื่อจองหมายเลขตั๋ว ผู้ผลิตที่จองช่องว่างสุดท้ายในบล็อกได้จะติดตั้งบล็อกถัดไปก่อนเขียนค่า จึงทำให้ผู้บริโภคไม่ข้ามบล็อกที่ถูกคืนค่าไปแล้วเมื่อค้นหาบล็อกถัดไป

  ผู้บริโภคของ `MpscSeg` จะอ่านเฉพาะช่องที่เผยแพร่แล้วเท่านั้น ส่วนผู้บริโภคของ `MpmcSeg` จะจองหมายเลขตั๋วก่อน แล้วจึงรอให้ผู้ผลิตที่เกี่ยวข้องเขียนค่าลงไป

  MPMC แบบไม่มีขอบเขตยังมี `MpmcShardSeg` ที่แยกช่องตามเธรดผู้ผลิต: แต่ละช่องเป็นคิวแบบแบ่งส่วนอิสระที่เก็บโปรโตคอลการคืนค่าทั้งหมดไว้เอง ผู้ผลิตและผู้บริโภคจึงไม่ต้องแย่งกันใช้แถวหมายเลขตั๋วเดียวกัน และผู้บริโภคจะสแกนเฉพาะช่องที่มีการใช้งานตามบิตแมป `used`

  ช่องจะถูกติดตั้งตามความต้องการ และแต่ละช่องจะแคชบล็อกสำรองไว้เพียงเล็กน้อย ช่องที่ไม่ได้ใช้งานจะไม่มีการจัดสรรบล็อกข้อความ
- แฟล็กการปลุก: `AwakeFlag` ดูแลสามสถานะ ได้แก่ `IDLE`, `NOTIFIED` และ `AWAKE` `mark_notified` จะคืนค่าทันทีเมื่อเป้าหมายตื่นอยู่แล้ว หากพบว่าการปลุกของผู้อื่นยังอยู่ระหว่างดำเนินการ จะรอให้การยึดสิทธิ์เสร็จสิ้นก่อน หากการยึดสิทธิ์ถูกเพิกถอน จะยึดสิทธิ์ใหม่และเรียก system call ส่วน `reset_to_idle` จะคืนค่าการปลุกที่แข่งขันกับการเข้าสู่โหมดสลีป เพื่อป้องกัน lost wakeup
- เกตสลีปแบบรวมศูนย์: `SleepGate` รวมสถานะควบคุมเกต การเติม cache line และการจับคู่ `light_barrier` / `heavy_barrier` ไว้ในที่เดียว เพื่อให้ selector, แกนรันไทม์ และ UI loop ใช้ร่วมกัน สถานะได้แก่ `IDLE`, `ARMED`, `PENDING` และ `SIGNALED` หลังยึดสิทธิ์จะอยู่ที่ `PENDING` ก่อน จะตั้งเป็น `SIGNALED` เมื่อปลุกสำเร็จเท่านั้น และหากล้มเหลวจะกลับไปที่ `ARMED` ดังนั้น ฝั่งที่เห็นการยึดสิทธิ์ซึ่งยังอยู่ระหว่างดำเนินการจะรอให้เสร็จสิ้น แทนที่จะถือว่าการปลุกที่ยังไม่ส่งถึงเป็นการแจ้งเตือนแล้ว `AwakeFlag` จะเพิกถอนบิต `NOTIFIED` เมื่อการปลุกล้มเหลว การลองใหม่จึงไม่ถูกขัดขวางด้วยเครื่องหมายจากครั้งก่อนของตนเอง
- การส่งมอบแบบครั้งเดียว: `oneshot` ใช้ `fetch_or` เพียงครั้งเดียวเพื่อเผยแพร่ค่าและปลุก ฝั่งรับอ่านเพียงครั้งเดียวก็รับค่าไปได้ waker แบบอะซิงโครนัสจะถูกเก็บแบบอินไลน์ การตรวจสอบซ้ำจะไม่สร้างคลอนซ้ำ รองรับการตรวจสอบแบบอะซิงโครนัส การรับแบบไม่บล็อก การยกเลิกฝั่งรับ และการปิดตาม drop
- backoff และ parking: `Backoff` และ `BackoffCfg` ดำเนินการตามงบสองระดับ ได้แก่ spin และ yield โดยค่าเริ่มต้นเลือกตามสถาปัตยกรรมและจำนวน CPU ที่ใช้ได้ ส่วน `set_cfg` สามารถเขียนทับการกำหนดค่าแบบ global ได้ โมดูล `park` มี `wait`, `wait_timeout`, `wake_one` และ `wake_all` ภายในโปรเซส รวมถึง `Doorbell` ที่จับคู่กับแบริเออร์แบบไม่สมมาตร
- อินเทอร์เฟซคิวระดับดิบ: `RawQueue` รวมการ push, pop และการสอบถามความยาวกับความจุไว้ด้วยกัน `RawSelectQueue` ใช้ `try_select` เพื่อรับ token และใช้ `read_token` เพื่อย้าย element โดยการใช้งาน MPMC จะยึดสล็อตในขั้นตอน select
- ลายนิ้วมือเลย์เอาต์ของส่วนหัว shared memory คำนวณด้วย FNV-1a ที่ implement ไว้ภายใน โดย ring และ slab แบบ shared ไม่ใช้ไลบรารีแฮช ส่วน `ihash` ใช้เฉพาะกับแคชตารางรอของ named semaphore บน Windows
- การรอข้ามโปรเซส: `OsSharedPark` ทำการ implement `SharedPark` ของ [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) โดย macOS ใช้ `os_sync_wait_on_address` ส่วน Linux ใช้ `FUTEX_WAIT_BITSET` พร้อมกำหนดเวลาหมดอายุจากนาฬิกามอนอโทนิก `ShmParkTable` และ `ShmParkCtx` จะวางตารางนับจำนวนการรอไว้ในการแมปที่แชร์ และคำนวณออฟเซ็ตจากที่อยู่ฐานของการแมป
- ring และ slab แบบ shared memory: `ShmSpscRing` และ `ShmMpscRing` แทนพอยน์เตอร์ภายในด้วย byte offset ที่สัมพันธ์กับ base address ของ mapping จึงสามารถ attach ที่ virtual address ต่างกันในโปรเซสต่าง ๆ ได้ ส่วน `ShmPagedSlab` ใช้หน้าขนาดคงที่ บิตแมป และ seqlock แบบมี generation เพื่อให้อ่าน snapshot ได้

## การควบคุมด้วย feature

- `default`: เปิดใช้งานทั้ง `std` และ `shm` พร้อมกัน
- `std`: เปิดใช้งาน `hio_trait/std`, `thiserror?/std`, `libc` และ `ihash` (เฉพาะเป้าหมาย Windows) พร้อมกัน เพิ่มการรอที่อยู่ภายในโปรเซสและดอร์เบลล์ (`park`, `Doorbell`, `OsSharedPark`), การส่งมอบแบบครั้งเดียวของ `oneshot`, การแปลง `ShmError` เป็น `std::io::Error` และการกำหนดค่าการถอยหลังโดยตรวจจับจำนวน CPU ตารางรอสัญญาณลักษณ์ชื่อของ Windows ใช้ `ihash`
- `shm`: เพิ่ม `thiserror` เข้ามา เพิ่ม `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` และ `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`
- `spin-stats`: เปิดใช้งาน `std` พร้อมกัน เพิ่มการถอยหลังเฉพาะเธรดและตัวนับการอ่านที่กำลังดำเนินการ (`spin_stat::Stats`, `take` และ `record_*`) เพื่อให้เครื่องมือวัดสามารถระบุสาเหตุการรอตามเธรดได้ ตัวนับของตัวเลือกจะอยู่ที่ `hio_chan::spin_stat` ปิดเป็นค่าเริ่มต้น เมื่อเปิดใช้งานแต่ละขั้นตอนการถอยหลังจะใช้คำสั่งเพิ่มขึ้นอีกไม่กี่คำสั่ง

เมื่อปิด `std` (ด้วย `--no-default-features`) แพ็กเกจทั้งหมดจะถูกคอมไพล์ด้วย `#![no_std]` + `alloc`: วงแหวนภายในโปรเซส, คิวแบบช่องเดียว, คิวแบบแบ่งส่วน, `Backoff`, `AwakeFlag` และ `ShmParkTable`/`ShmParkCtx` ยังคงใช้งานได้ ขั้นตอนการปล่อยเธรดของการถอยหลังจะถอยกลับไปใช้ `core::hint::spin_loop()` ส่วนบาร์ริเออร์จะใช้ `fence` ของฮาร์ดแวร์ล้วนๆ ส่วน `park`, `Doorbell`, `OsSharedPark` และการแปลง `std::io::Error` จะถูกลบออก หากปิด `shm` ด้วย วงแหวนหน่วยความจำที่แชร์, สลับหน่วยความจำที่แชร์, `ShmError` และการพึ่งพา `thiserror` จะถูกลบออกไปอีก ทำให้ต้นไม้การพึ่งพาทันใดไม่มี `std`, `libc` และ `windows-sys`

## โครงสร้างไฟล์

มีเพียงการ implement ที่ถูกอ้างอิงจากภายนอกตามพาธเท่านั้นที่ยังคง `pub mod` ไว้ (`backoff`, `barrier`, `park`, `spin_stat`) ส่วนโมดูลอื่นๆ เป็นส่วนตัว และสมาชิกที่เปิดเผยจะถูกส่งออกแบบเรียบจากรากของ crate ทั้งหมด

- `src/lib.rs`: การประกาศโมดูล การควบคุมด้วย feature และการส่งออกสาธารณะ
- `src/raw.rs`: trait `RawQueue` และ `RawSelectQueue`
- `src/pad.rs`: wrapper `CachePad` สำหรับจัดแนว cache line
- `src/lap.rs`: การคำนวณ ticket และการแมปตำแหน่งสล็อตของ ring แบบจำกัดขนาด
- `src/heap.rs`: ลดขนาดการคืนค่าฮีปภายใต้ glibc เพื่อหลีกเลี่ยงการเรียก `malloc_trim` ทุกครั้งที่ปล่อยหน่วยความจำ
- `src/shm_util.rs`: ฟังก์ชันช่วยในการจัดเรียง การคำนวณเลย์เอาต์ และการตรวจสอบขอบเขตของพื้นที่ที่แชร์
- `src/spsc_ring.rs`: ring SPSC แบบจำกัดขนาดและตัวแปรแบบจัดสรร lazy
- `src/mpsc_ring.rs`: ring MPSC แบบจำกัดขนาด
- `src/mpmc_ring.rs`: ring MPMC แบบจำกัดขนาด
- `src/turn_ring.rs`: วงแหวนหมายเลขตั๋วที่ `MpscRing` และ `MpmcRing` ใช้ร่วมกัน เป็นประเภทภายในและไม่ได้ส่งออกสู่ภายนอก
- `src/seg_spare.rs`: พูลบล็อกสำรอง `SparePool` และโปรโตคอลบล็อก `SpareBlock` ของคิวแบบแบ่งส่วน เป็นประเภทภายใน
- `src/one.rs`: คิว SPSC, MPSC และ MPMC ที่มีความจุ 1
- `src/seg_spsc.rs`: คิว SPSC แบบแบ่งส่วนที่ไม่จำกัดขนาด
- `src/seg_mpsc.rs`: คิว MPSC แบบแบ่งส่วนที่ไม่จำกัดขนาด ใช้ห่วงโซ่ ticket เพียงชุดเดียว และเป็น FIFO ระดับ global ข้ามผู้ผลิต
- `src/seg_shard.rs`: กลไกช่องที่คิวแบบแยกช่องของ MPSC และ MPMC ใช้ร่วมกัน: แคชช่องของเธรด, ตารางติดตั้งแบบเฉื่อย, การแข่งขันในการติดตั้งครั้งแรก, การคืนค่าบล็อกสำรอง, การสแกนด้วยบิตแมป และการทำลาย (คุณสมบัติ `std`)
- `src/seg_mpsc_shard.rs`: รูปแบบที่แยกช่องตามเธรดผู้ผลิตของ MPSC แบบไม่มีขอบเขต แต่ละช่องเป็น `MpscSeg` อิสระ ภายในเธรดเดียวกันเป็น FIFO แต่ข้ามเธรดไม่เรียงลำดับ (คุณสมบัติ `std`)
- `src/seg_mpmc.rs`: คิว MPMC แบบแบ่งส่วนที่ไม่จำกัดขนาด ใช้ห่วงโซ่ ticket เพียงชุดเดียว และเป็น FIFO ระดับ global ข้ามผู้ผลิต
- `src/seg_mpmc_shard.rs`: รูปแบบที่แยกช่องตามเธรดผู้ผลิตของ MPMC แบบไม่มีขอบเขต แต่ละช่องเป็น `MpmcSeg` อิสระ ผู้บริโภคจะสแกนทุกช่อง ภายในเธรดเดียวกันเป็น FIFO แต่ข้ามเธรดไม่เรียงลำดับ (คุณสมบัติ `std`)
- `src/awake.rs`: แฟล็กการปลุกแบบสามสถานะ
- `src/sleep_gate.rs`: เกตสลีป `SleepGate` รวมถึงสถานะ `PENDING` สำหรับการยึดสิทธิ์ที่ยังอยู่ระหว่างดำเนินการ
- `src/oneshot.rs`: การส่งมอบค่าเดียวแบบครั้งเดียวด้วย `OneshotTx`, `OneshotRx` และ `oneshot` (feature `std`)
- `src/backoff.rs`: backoff แบบ spin และ yield
- `src/park.rs`: การรอตามแอดเดรส การปลุก และ doorbell ภายในโปรเซส (feature `std`)
- `src/barrier.rs`: เมมโมรีบาร์ริเออร์สำหรับขอบเขตการปลุก แบ่งเป็นสี่กลุ่ม
  - การจับคู่แบบไม่สมมาตร: `light_barrier`, `heavy_barrier`, `light_barrier_free` เมื่อ Linux ลงทะเบียน expedited `membarrier` จะไม่มี hardware fence ใน hot path ส่วน Windows จะใช้ `compiler_fence` ร่วมกับ cold path `FlushProcessWriteBuffers` โดย `light_barrier_free` จะรายงานว่า half-light ของเครื่องนี้ต้องการ hardware fence หรือไม่ เพื่อให้ฝั่งผู้เรียกเลือกใช้ได้ระหว่างโปรโตคอลสองแบบ
  - SC แบบสมมาตร: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`
  - ตัวช่วยตรวจหาหลัง RMW: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`
  - parking fence: `park_fence`
- `src/park_shared.rs`: ไดรเวอร์ `SharedPark` ข้ามโปรเซส (feature `std`) และตารางรอแบบ shared ที่ใช้ได้โดยไม่มี `std`
- `src/shm_ring.rs`: ring SPSC และ MPSC แบบ shared memory (feature `shm`)
- `src/shm_slab.rs`: slab แบบแบ่งหน้าบน shared memory (feature `shm`)
- `src/spin_stat.rs`: ตัวนับการถอยห่างและจำนวนการอ่าน inflight ระดับเธรด (ฟีเจอร์ `spin-stats`)
- `src/error.rs`: `ShmError` (feature `shm`)

## การใช้งานและอินเทอร์เฟซ

ทั้ง ring, single-slot และ segmented queue ภายในกระบวนการล้วน implement `hio_queue::RawQueue` เมธอดด้าน push และ pop ล้วนเป็น `unsafe`: ผู้เรียกต้องรับประกันว่าแต่ละ queue มีจำนวนผู้ผลิตและผู้บริโภคตามที่อนุญาต SPSC มีผู้ผลิตหนึ่งและผู้บริโภคหนึ่ง MPSC มีผู้ผลิตหลายคนและผู้บริโภคหนึ่ง MPMC อนุญาตจำนวนใดก็ได้ `len`, `cap`, `is_empty` และ `is_full` เป็นเคอร์เซอร์อ่านอย่างเดียวที่แชร์ได้อย่างปลอดภัย `MultiProducer` และ `MultiConsumer` เป็น trait ที่ระบุว่า queue อนุญาตให้มีผู้ผลิตหรือผู้บริโภคหลายคน ซึ่ง channel ระดับสูงจะใช้ข้อมูลนี้จำกัดการ clone handle ของ endpoint `LazySpscRing` implement เฉพาะ `RawQueue` ส่วน ring แบบมีขอบ, single-slot queue และ segmented queue ที่เหลือ implement ทั้ง `RawQueue` และ `RawSelectQueue` เพื่อให้ selector ดึงข้อมูลได้สองขั้นตอน

### ring แบบจำกัดขนาด

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ตัวอย่างนี้คือผู้ผลิตและผู้บริโภคเพียงรายเดียว
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

ดูเวอร์ชันที่รันได้ที่ `examples/queue_basic.rs` (สาธิตทั้งการส่งต่อแบบ single-slot และ segmented queue)

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` และ `MpmcRing::new(cap)` สร้างคิวที่มีความจุเชิงตรรกะเป็น `cap`

`SpscRing` และ `LazySpscRing` มี `unsafe push_batch` และ `unsafe pop_batch` ส่วน `MpscRing` มี `unsafe pop_batch` (ผู้เรียกต้องเป็นผู้บริโภคเพียงรายเดียว) `unsafe pop_batch_mapped` ของ SPSC จะยังคงเลื่อนเคอร์เซอร์ผู้บริโภคต่อแม้ closure สำหรับ map จะ panic โดย slot ที่ดึงแล้วจะไม่ถูกอ่านซ้ำ และ closure ห้ามเรียกกลับเข้า ring เดียวกัน `LazySpscRing` จะไม่จัดสรรอาร์เรย์ slot จนกว่าจะเขียนครั้งแรก และ `is_allocated` จะรายงานสถานะดังกล่าว

`MpscRing` และ `MpmcRing` ใช้ `TurnRing` สำหรับหมายเลขตั๋วภายในร่วมกัน เพื่อระบุตำแหน่ง slot ตามหมายเลขตั๋ว ใช้สแตมป์ slot แบบ `Release` เพื่อเผยแพร่ element พร้อม barrier แบบไม่สมมาตร (light barrier สำหรับผู้ผลิต heavy barrier สำหรับฝั่งที่หยุดรอ) จับคู่กับการตรวจ queue ว่างของ selector ฝั่ง consumer ของ `MpscRing` จะเขียนเฉพาะ cache word ของตัวเอง ไม่ทำ CAS

### การส่งมอบแบบสล็อตเดียวและคิวแบบแบ่งส่วน

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ตัวอย่างนี้คือผู้ผลิตและผู้บริโภคเพียงรายเดียว
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` และ `OneMpmc::new()` ไม่รับความจุ โดยมีความจุเชิงตรรกะคงที่ที่ 1 และฝังสถานะกับสล็อตไว้ใน struct แบบ inline

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` สร้าง queue แบบไม่มีขอบ `push` ไม่คืนค่าความล้มเหลว แต่เป็น `unsafe` ผู้เรียกต้องเป็นผู้ผลิตเพียงรายเดียว `try_pop` ก็ต้องการผู้บริโภคเพียงรายเดียวเช่นกัน `trim_spare` จะปล่อยบล็อกใน spare pool และคืนจำนวนที่ปล่อย

### การปลุก backoff และ parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ฝั่งผู้ส่ง: คืน true เมื่อเป้าหมายตื่นอยู่แล้ว โดยไม่ต้องเรียก system call หากการปลุกที่อยู่ระหว่างดำเนินการยังไม่เสร็จสิ้น ให้เรียก system call ด้วยตนเอง
let already_awake = flag.mark_notified();
// ลูปของเป้าหมาย: เผยแพร่ IDLE และคืนค่าว่ามีการปลุกที่แข่งขันอยู่หรือไม่
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

ดูเวอร์ชันที่รันได้ที่ `examples/wake_backoff.rs`

`new` ของ `AwakeFlag` คืนสถานะ `AWAKE` `set_awake` ล้างการแจ้งเตือนที่ค้างอยู่ และ `reset_to_idle` เผยแพร่ `IDLE` ก่อนเข้าสู่โหมดสลีป `mark_notified` บันทึกการปลุกและรายงานว่าครั้งนี้ต้องใช้ system call หรือไม่ หากเป้าหมายตื่นอยู่จะคืนค่าจริง หากมีเพียงบิต `NOTIFIED` แสดงว่าการเรียกของผู้ส่งอีกรายยังอยู่ระหว่างดำเนินการ จึง spin แบบจำกัดรอบและ yield เพื่อรอให้เสร็จสิ้นก่อน หากเป้าหมายเปลี่ยนเป็น `AWAKE` จะถือว่าส่งถึงแล้ว แต่หากการยึดสิทธิ์ถูกเพิกถอน จะยึดสิทธิ์ใหม่และคืนค่าเท็จ เพื่อให้ผู้เรียกเป็นฝ่ายเรียก system call

`BackoffCfg::new(spin_limit, yield_limit)` ระบุงบ `Backoff::new` ใช้การกำหนดค่า global ปัจจุบัน `with_cfg` ใช้การกำหนดค่าที่ระบุอย่างชัดเจน `with_profile` รับความลึกของ spin และ yield ที่ได้จาก `HardwareProfile` ส่วน `for_selector_wait` ใช้สำหรับการรอแบบบล็อกของ selector `spin`, `snooze` และ `yield_now` เดินลำดับการ backoff `is_done` รายงานว่างบหมดแล้ว และ `reset` เริ่มใหม่ `set_cfg` เขียนทับการกำหนดค่าระดับโปรเซส ส่วน `active_cfg` คืนการกำหนดค่าที่มีผลอยู่

`wait`, `wait_timeout`, `wake_one` และ `wake_all` ในโมดูล `hio_queue::park` ทำงานกับ `AtomicU32` ส่วน `Doorbell` มี `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` และ `park_until`

### อินเทอร์เฟซคิวระดับดิบ

`RawQueue` นิยาม `Item` และ `IS_BOUNDED` พร้อมเมธอดต่อไปนี้:

- `unsafe try_push_ptr`: ย้าย element หนึ่งรายการจากพอยน์เตอร์ เมื่อสำเร็จ ownership จะโอนให้คิว
- `unsafe try_push`, `unsafe try_push_one`: push เข้าแบบ pass-by-value หากล้มเหลวจะคืนค่าเดิม ผู้เรียกต้องเป็นผู้ผลิตที่ queue อนุญาต `try_push_one` จะตรวจเพียงครั้งเดียว: ถ้า ring เต็มจะล้มเหลวทันที โดยไม่รันการ spin แบบ backoff ของฝั่งส่งที่ถูกบล็อกเมื่อ ring เต็ม เพื่อให้การส่งแบบ async และ `try_send` จัดการ retry budget เอง
- `unsafe try_pop`, `unsafe try_pop_final`: ดึง element ออก ผู้เรียกต้องเป็นผู้บริโภคที่ queue อนุญาต โดยตัวหลังใช้ให้ทาง wait และ select ได้ตรวจสอบซ้ำ
- `len`, `cap`, `is_empty`, `is_full`: สอบถามความยาวและความจุ โดย `cap` ของคิวแบบไม่จำกัดขนาดคืน `None`

`RawSelectQueue` เพิ่ม `Token` และ `CLAIM_ON_SELECT` พร้อมเมธอดต่อไปนี้:

- `unsafe try_select`: พยายามเลือก element ถัดไปที่อ่านได้และคืน token หาก `CLAIM_ON_SELECT` เป็น true จะจอง slot ไปพร้อมกัน
- `unsafe read_token`: ย้าย element ออกตาม token
- `unsafe drop_token`: ทิ้ง token ที่ยึดสล็อตไว้แต่ยังไม่ได้อ่าน ต้องเรียกเมื่อ `CLAIM_ON_SELECT` เป็น true

`MpmcRing`, `OneMpmc`, `MpmcSeg` และ `MpmcShardSeg` มี `CLAIM_ON_SELECT` เป็น true ส่วน implement อื่นเป็น false

`CachePad<T>` จัดค่าให้ตรงกับขนาด cache line สร้างด้วย `CachePad::new` ฟิลด์สาธารณะเก็บค่าภายในโดยตรง

### การรอข้ามโปรเซส

`OsSharedPark` implement `wait_u32`, `wake_one` และ `wake_all` ของ `hio_trait::SharedPark` โดย macOS จะ resolve `os_sync_wait_on_address` ผ่าน `dlsym` Linux ใช้ `FUTEX_WAIT_BITSET` พร้อม deadline ของ monotonic clock ส่วน Miri ใช้ตารางภายในกระบวนการ ระบบอื่นคืนค่า `Unsupported` ตารางภายในกระบวนการแบ่ง bucket ด้วย hash ของที่อยู่ `wake_one` จะปลุกทั้ง bucket ทำให้ผู้รอคนอื่นใน bucket ตรวจค่าของตัวเองอีกครั้งแล้วกลับไป park ใหม่ ที่ที่อยู่ชนกันจะไม่ทำให้ wake หายไป

`ShmParkTable<BUCKET>` คือตารางนับการรอที่อยู่ส่วนหัวของ shared region ประกอบด้วย `magic`, `region_hash` และ `wait_cnt_li` โดย `init_in_place(region_hash)` จะทำ init ให้สมบูรณ์ แต่ละ bucket word จะเก็บ epoch ที่หมุนใน 16 บิตสูง และจำนวนการรอของ epoch ปัจจุบันใน 16 บิตต่ำ การรอข้าม process บน Windows จะหมุน 16 named semaphore ตาม `epoch & 15` ทำให้ที่อยู่ต่างกันใน bucket เดียวกันจะไม่แย่ง wake จากกัน

`ShmParkCtx::new(table, base_addr)` ผูกตารางการรอเข้ากับ base address ของ mapping ใน process ปัจจุบัน `rel_offset` จะแปลงที่อยู่แบบ atomic เป็น offset ภายใน mapping บน Windows context นี้จะถือ handle ของ named semaphore ที่เปิดไว้สำหรับการรอข้าม process และจะ `CloseHandle` อย่างเป็นที่เดียวเมื่อ context ถูกทำลาย โดยไม่มีการ cache ถาวรระดับ process อีกต่อไป

### ring แบบ shared memory และโครงสร้างแบบแบ่งหน้า

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

ดูเวอร์ชันที่รันได้ที่ `examples/shm_ring.rs`

`ShmSpscRing` และ `ShmMpscRing` ต้องจัดตำแหน่งฐานของบริเวณที่แชร์ร่วมกันให้ตรงกับขอบเขต 128 ไบต์เป็นอย่างน้อย โดย `ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` จะอยู่ที่ออฟเซ็ต 0、128、256 ตามลำดับ ประเภทสมาชิกของวงแหวนทั้งสองต้องรองรับ `Copy` ส่วน `ShmPagedSlab` ต้องการ `ShmPlain` กล่าวคือ ประเภท `Copy` ที่ไม่มี padding ไม่มีพอยน์เตอร์ และรองรับรูปแบบบิตใดก็ได้ ปัจจุบันสเกลาร์และอาร์เรย์ได้ดำเนินการแล้ว `usize` และ `isize` ใช้ความกว้างของคำเดียวกันทั้งสองฝั่ง หากแชร์ข้ามสถาปัตยกรรมต้องเปลี่ยนไปใช้ประเภทความกว้างคงที่

โครงสร้างที่กำหนดเองด้วย `#[repr(C)]` สามารถดำเนินการเองได้หากฟิลด์ไม่มี padding:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: ฟิลด์จัดเรียงกระชับโดยไม่มี padding และรูปแบบบิตทั้งหมดของจำนวนเต็มถือว่าใช้ได้
unsafe impl ShmPlain for Row {}
```

การสร้างและ attach:

- `required_byte_len(cap)` คืนจำนวนไบต์ที่แน่นอน
- `init_in_slice` เริ่มต้นภายใน slice ที่เขียนได้
- `unsafe init_raw` เริ่มต้นบนพอยน์เตอร์ดิบของ mapping
- `unsafe attach_raw` และ `unsafe attach_shm` attach กับ mapping ที่เริ่มต้นแล้ว โดย `attach_shm` รับ `hio_trait::ShmRegion`

`ShmSpscRing` มี `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` และ `cap` ส่วน `ShmMpscRing` มี `try_push`, `try_pop`, `len`, `is_empty` และ `cap`

ring SPSC แยกสถานะของผู้ผลิตและผู้บริโภค เหมาะกับการใช้หนึ่ง ring ต่อ PID ของ worker process แต่ละตัว ring MPSC ถือว่าผู้ผลิตเชื่อถือกัน หากผู้ผลิตขัดข้องหลังยึด `tail` แต่ก่อนเผยแพร่ `slot.turn` ผู้บริโภคจะหยุดอยู่ที่สล็อตซึ่งยังไม่สมบูรณ์นั้น

`ShmPagedSlab<T: ShmPlain>` จัดสรรสล็อตภายในบริเวณที่แมปไว้ล่วงหน้าแบบคงที่ และให้ฟังก์ชัน `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` และ `for_each_live`

หาก closure ของ `update` เกิด panic สล็อตจะถูกคืนค่าเป็นสถานะ `TAG_LIVE` ก่อนการอัปเดต โหลดไม่ถูกเขียนทับ และแฮนเดิลเดิมยังคงใช้ได้ ส่วนสล็อตที่จัดสรรไปแล้วจะแก้ไขบิตในบิตแมปที่ถูกลบโดย `free` ที่มาล่าช้า

หากฝั่งผู้เขียนเกิดการแครชระหว่าง `alloc` หรือ `update` สล็อตนั้นจะติดอยู่ในสถานะกำลังเขียนถาวร: `free`、`update` และ `try_read_snapshot` จะล้มเหลวทั้งหมด และสล็อตนั้นจะไม่ถูกจัดสรรอีกต่อไป ขอบเขตความล้มเหลวของฝั่งวงแหวนระบุไว้ในเอกสารโมดูลของ `src/shm_ring.rs` ส่วนฝั่ง slab คือข้อความนี้

สถานะของสล็อตถูกทำเครื่องหมายด้วย `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` และเมื่อเจนเนอเรชันถึง `SHM_GEN_MAX` จะถูกปลดระวางถาวร `ShmHandle` จะรวมหมายเลขเพจ หมายเลขสล็อต และเจนเนอเรชันไว้ด้วยกัน พร้อมให้ `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` และ `from_u64`

`ShmError` ประกอบด้วย `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` และ `SlabFull` ส่วน `ShmSlabHdr` คือโครงสร้างส่วนหัวของ slab ที่ส่งออกใช้งาน; โครงสร้างสล็อตไม่ถูกส่งออกใช้งานภายนอก

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
