# hio_mesh

ชั้นการสื่อสารข้ามคอร์นของ hio runtime สำหรับ runtime แบบ shared-memory หลายคอร์นและ thread-bound แต่ละคู่คอร์นมีช่อง directed SPSC (single-producer single-consumer) หนึ่งช่อง แต่ละคอร์นมี inbox ที่ producer ภายนอกเขียนได้แบบ concurrent หนึ่งอัน และใช้ sleep-edge ประสานการปลุกข้ามคอร์น.

เหนือช่องทางและกล่องรับข้อความมีระบบย่อยสามระบบ: `SockDispatcher` กระจายซ็อกเก็ตที่ยังไม่ผูกซึ่งได้รับจากฝั่งรับฟังไปยังแต่ละคอร์ตามภาระ; `SpawnHub` สร้างกล่องรับข้อความตามคอร์และแบ่งเป็น worker กับ client โดย `SpawnClient::spawn_on` ส่ง future ที่เป็น `!Send` ไปยังคอร์ที่กำหนดเพื่อดำเนินการ; `Sharded<T>` ถืออินสแตนซ์บริการที่เป็น `!Send` หนึ่งชุดต่อคอร์บนเธรดเฉพาะ และมีจุดเข้าเรียกข้ามคอร์ `Sharded` ใช้ `SpawnInbox` ภายในแต่ละพาร์ติชันและช่องปลุก `WakeSlot` โดยตรง ไม่ผ่าน `SpawnHub` หรือ `WakeMatrix` เส้นทางเหล่านี้ส่งต่อความเป็นเจ้าของเท่านั้น ไม่แชร์สถานะงาน

## ลักษณะหลัก

- เมทริกซ์ SPSC แบบมีทิศทางที่จัดสรรตามความจำเป็น (lazy allocation): `MeshSpscMatrix::new(core_cnt, ring_cap)` จัดสรรเฉพาะ header `core_cnt²` ตัวของ `CachePad<LazySpscRing<T>>` เท่านั้น ตัวเลข slot จัดสรรเมื่อมีการเขียนครั้งแรก คู่ที่มีทิศทางที่ไม่มีการสื่อสารและแนวทแยงที่ไม่ได้ใช้ไม่กินพื้นที่ slot `CachePad` จัดแนว 128 ไบต์ทั้ง x86_64 และ aarch64 คู่ที่มีทิศทางข้างเคียงไม่แย่ง cache line กัน เมทริกซ์เป็น `!Sync`, `split` แยก `CoreEndpoint` ออกมาหนึ่งต่อคอร์; endpoint เป็น `Send` แต่ `!Sync` รับประกันว่า ring แต่ละเส้นมี thread ผู้ผลิตหนึ่งตัวและผู้บริโภคหนึ่งตัวเท่านั้น
- กล่องรับข้อความ MPSC แบบแบ่งส่วนไร้กล่อง: `MpscInbox<T>` เก็บค่าโดยตรงด้วย `hio_queue::MpscSeg<T>` ไม่จัดสรรก่อนการเข้าคิวครั้งแรก การไหลที่สม่ำเสมอใช้บล็อก 64 ช่องซ้ำและสำรองบล็อกไว้สองบล็อก ไม่บรรจุกล่องให้แต่ละข้อความอีกต่อไป ก่อนเข้าคิวจะเรียก `pending_cnt.fetch_add(1, Release)` ก่อนแล้วจึงเขียนค่า การตรวจซ้ำที่ขอบการนอนจะไม่พลาดองค์ประกอบที่กำลังเผยแพร่; `try_pop` หลังจากดึงออกจะเรียก `fetch_sub(1, Release)` เมื่อพบองค์ประกอบที่จองที่แต่ยังไม่เผยแพร่จะถอยกลับแทนการหมุนเปล่า `trim_spare` คืนบล็อกสำรองได้ แฮนเดิลผู้ผลิต `MpscPush<'_, T>` และ `InboxTx<T>` อิมพลีเมนต์ `Sync` เพื่อรองรับการเขียนร่วมกันจากผู้ผลิตหลายราย `InboxRx<T>` และ `MpscInbox` ให้ `recv_async` และ `drain_async` แบบไร้การโพลผ่านช่องปลุกไร้ล็อกขนาดหนึ่งไบต์ `InboxWaker`
- การปลุกแบบ sleep-edge: `CoreWakeGate<R>` ประสานทั้งสองด้านด้วย 4 สถานะ `CORE_RUNNING` `CORE_SLEEPING` `CORE_PENDING` `CORE_NOTIFIED` state machine ใช้ `hio_queue::SleepGate` เดิม แบ่งปัน Dekker edge เดียวกับ executor และองค์ประกอบ hio อื่น producer publish ข้อความก่อน จากนั้น `light_barrier` แล้วค่อยอ่านสถานะ; เฉพาะขอบแคบ `CORE_SLEEPING -> CORE_PENDING` เท่านั้นที่เรียก `RemoteWake` เข้า kernel หลัง backend รับแล้วจึงตั้ง `CORE_NOTIFIED` producer ที่ชน `CORE_PENDING` จะรอให้ claim คราวนี้ตั้งหลัก ไม่ถือว่า claim ที่ยังไม่ได้ส่งถึงคือได้แจ้งแล้ว; ถ้าการปลุกล้มเหลวจะคืน edge กลับ `CORE_SLEEPING` producer ถัดไป (หรือ caller retry) จะเริ่มปลุกใหม่ consumer `prepare_sleep` เข้าสถานะ sleep ก่อน (การนี้มาพร้อม flush write buffer ของทั้ง process) แล้วค่อย re-check queue อนุญาต suspend ได้ก็ต่อเมื่อไม่มีงานจริง; หลัง suspend กลับมาแล้วจึงเรียก `finish_sleep` `WakeMatrix<R>` เก็บ gate แบบ cache-line-aligned แยกกันสำหรับแต่ละคอร์น สร้างอิสระด้วย `new` หรือแบ่งปัน `CoreState` ของ executor ด้วย `new_with_state` ได้.
- การดำเนินการ future ที่เป็น `!Send` จากระยะไกล: ข้อจำกัดของ `SpawnClient::spawn_on` คือ `F: AsyncFnOnce() -> T + Send + 'static` และ `T: Send + 'static` สภาพแวดล้อมของ closure และเอาต์พุตต้องข้ามเธรดได้ future ที่ closure สร้างภายในคอร์เป้าหมายสามารถเป็น `!Send` ได้ และสามารถถือ `Rc`, `Cell`, `RefCell` คอร์เป้าหมายดำเนินการ closure หลังจากเธรดเข้าสู่ `CoreContext` และจัดตาราง future ด้วย `try_spawn_local`; panic ถูกจับและแปลงเป็น `MeshError::TaskPanicked` ผลลัพธ์ส่งกลับผ่าน `RemoteJoinHandle<T>` ซึ่งอิงช่องค่าเดียวไร้ล็อก `hio_queue::Oneshot` คอร์เป้าหมายเผยแพร่ผลลัพธ์โดยไม่ล็อก สามารถรอได้จากคอร์เดิม คอร์ที่สาม หรือ executor ภายนอก; การทิ้งแฮนเดิลเพียงยกเลิกการรอ ไม่ยกเลิกงาน งานเข้าคิวก่อนแล้วจึงปลุก `spawn_on` จึงคืน `(RemoteJoinHandle<T>, Result<()>)`: ชั้นนอกบอกเพียงว่ายังไม่เข้าคิว ชั้นในรายงานผลการปลุกของงานที่เข้าคิวแล้ว เมื่อปลุกล้มเหลวจะคืน `MeshError::WakeFailed` งานยังอยู่ในกล่องรับข้อความและแฮนเดิลยังใช้ได้ ผู้เรียกใช้ `SpawnClient::notify` ลองปลุกใหม่แล้ว await แฮนเดิลรับผลตามปกติ ไม่ต้องส่งซ้ำและผลลัพธ์ไม่สูญหาย
- คอนเทนเนอร์แบ่งส่วนสมมาตร: `Sharded<T>` สร้างอินสแตนซ์บริการที่เป็น `!Send` หนึ่งชุดต่อคอร์บนเธรดเฉพาะ `invoke_on` / `invoke_on_all` / `map_reduce` เรียกข้ามคอร์และรวบรวมผลลัพธ์ `stop` ระบายงานก่อนแล้วจึงเก็บคืนทีละรายการ `invoke_on` ส่งการปลุกเพียงครั้งเดียว: หลังจากงานเขียนลง `SpawnInbox` ของพาร์ติชันนั้น ตัวปลุกรากของพาร์ติชันเองจะมาร์ก Future เป้าหมายและปลุกลูปพร้อมกัน; ลูปพาร์ติชันและสัญญาณหยุดใช้ช่องปลุกไร้ล็อกภายในเดียวกัน `WakeSlot` เมื่อแทนที่ตัวปลุกเก่าจะเพียงแขวนกล่องเก่าไว้ในรายการปลดระวาง แล้วรอให้ช่องถูกทำลายจึงปล่อย จุดเริ่มต้นแบ่งเป็นสามระดับ: `start_with` เริ่มด้วยพารามิเตอร์หน่วย `start_with_arg` รับพารามิเตอร์ต่อคอร์ `start_with_enter` ติดตั้งการ์ดเข้าที่มีอายุเท่าเธรนทำงานจนสิ้นสุดหลังจากสร้างไดรเวอร์ ครอบคลุม `init` และการเรียกทั้งหมด; `start_with_enter_tick` ให้ executor ของพาร์ติชันใช้มาตรารอบclock ของรันไทม์ผู้เรียก `core_cnt`, `stop` และ `stop_blocking` ใช้สอบถามจำนวนพาร์ติชันและการปิดแบบอะซิงโครนัสหรือซิงโครนัสตามลำดับ
- การกระจายซ็อกเก็ต: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` กำหนดจำนวนคอร์ ความจุริง เมทริกซ์ปลุก และนโยบายการเลือกไว้คงที่ `split` ให้ `SockCorePort` หนึ่งตัวต่อคอร์ พร้อม `Arc<CoreLoadTable>` และ `Arc<WakeMatrix<R>>` ที่แชร์ร่วมกัน `CoreLoadTable` มี `AtomicU32` ที่จัดเรียงตามแคชไลน์หนึ่งตัวต่อคอร์; `SelectPolicy::PowerOfTwo` อ่านแบบผ่อนเพียงสองครั้งและเลือกเป้าหมายในเวลาคงที่ `RoundRobin` ใช้เคอร์เซอร์ส่วนตัวของพอร์ต `LeastLoaded` สแกนเชิงเส้น; แหล่งสุ่มคือ `fastrand::Rng` โดยผู้เรียกให้ซีด ทุกครั้งที่กระจายจะให้ `OwnedConnGuard::acquire` จองช่องโหลดเป้าหมายก่อน เมื่อริงเต็ม ถูกยกเลิก หรือปิด จะย้อนกลับอัตโนมัติเมื่อซองถูกทำลาย คอร์เป้าหมายรับ `AdoptedSock<S>` ผ่าน `try_recv_from` หรือ `drain_inbox` จำนวนโหลดคงอยู่ตลอดที่ซ็อกเก็ตยังมีชีวิต หลังจาก guard ปล่อยจะลดจำนวนของคอร์นั้นลงหนึ่ง และเป็นศูนย์เมื่อไม่มีการเชื่อมต่ออื่น `dispatch_to` ส่งตรงไปยังคอร์ที่กำหนด `try_recv_envelope_from` ดึง `SockEnvelope<S>` พร้อม guard กลับมา; `new_from_remote_li` สร้างตัวกระจายโดยตรงด้วยแฮนเดิลปลุกต่อคอร์ `load_table` / `wake_gate` / `has_pending` ให้เธรนทำงานสอบถามได้

## โครงสร้างไฟล์

- `src/lib.rs`: คำประกาศโมดูล, re-export ที่ราก crate, เอกสารระดับ crate และ lint constraint ทั่วโลก
- `src/error.rs`: แขน failure แต่ละแบบของ `MeshError` และ alias ของ `Result<T>`
- `src/spsc.rs`: `MeshSpscMatrix` และ endpoint ต่อคอร์ `CoreEndpoint`
- `src/mpsc.rs`: `MpscInbox` และ producer handle `MpscPush`
- `src/wake.rs`: edge แบบ 4 สถานะของ `CoreWakeGate` และ `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub` `SpawnClient` `SpawnWorker` และ `RemoteJoinHandle` ที่อาศัย `hio_queue::Oneshot`.
- `src/sharded/`: `Sharded<T>` คอนเทนเนอร์แบ่งส่วนสมมาตร ประกอบด้วยกล่องรับข้อความ ช่องปลุก การจับมือเริ่มต้น สัญญาณหยุด และวงจรชีวิตของเธรนทำงานของแต่ละพาร์ติชัน; ขอบเขตล่างของสแตกเธรนทำงานสอดคล้องกับรันไทม์
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` และ `SelectPolicy`
- `examples/spawn_dispatch.rs`: demo เต็มรูปแบบของการประมวลผล `!Send` future แบบรีโมตและการกระจาย socket ตามคอร์

## การใช้งานและ interface

ตัวอย่างที่ run ได้เต็มรูปแบบด้านล่างตรงกับ `examples/spawn_dispatch.rs`:

```rust
//! รัน `!Send` future บน working core และกระจาย socket ไปยังแต่ละคอร์นของ mesh.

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

/// รับ working core ที่ spawn จาก remote.
const SPAWN_CORE: usize = 0;

/// จำนวน socket ที่ส่งให้ dispatcher.
const CONN_CNT: usize = 16;

/// จำนวนคอร์นที่ dispatcher ครอบคลุม.
const CORE_CNT: usize = 3;

/// ring capacity: socket ทุกอันที่กระจายต้องรับได้ ไม่ rollback เพราะ queue เต็ม.
const RING_CAP: usize = CONN_CNT;

/// งบประมาณ job และ task ต่อรอบที่ worker thread ประมวลผล.
const BUDGET: usize = 32;

/// จำลอง linear socket: ไม่ `Copy` ดังนั้นตอนกระจายจะ move เหมือน descriptor จริง.
struct MockUnboundSock {
  /// unique identifier แทน file descriptor.
  fd_id: usize,
}

/// deterministic peer address ที่ derive จาก socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// wake handle ที่รองรับด้วย unbounded channel.
///
/// การปลุกที่ส่งระหว่าง sleep re-check กับ suspend จะค้างใน queue ดังนั้น
/// worker thread จะไม่ block บน notification ที่เกิดแล้ว.
#[derive(Clone)]
struct ParkWake {
  /// ปลุก worker thread ที่ suspend อยู่.
  tx: Sender<()>,
}

impl ParkWake {
  /// สร้าง receiver ที่ worker thread ถือพร้อม handle ที่คู่กัน.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// สร้าง handle สำหรับคอร์นที่ไม่เคย suspend.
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

/// local task waker ที่ปลดการรอของ thread ที่ suspend.
struct ThreadWake {
  /// thread ที่ block อยู่ใน `block_on`.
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

/// drive `fut` บน calling thread จนเสร็จ.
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

/// drain spawn job และ local task ของคอร์นเดียวจน `stop` ถูกตั้ง.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` รัน queued job ก่อน แล้วจึง re-check inbox
    // และ local queue ภายใต้ full barrier ของ sleep gate จึงค่อยอนุญาต suspend.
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

/// รัน `!Send` future บน `SPAWN_CORE` แล้วรอผล.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // ผลลัพธ์ชั้นในรายงานผลการปลุกของงานที่เข้าคิวแล้ว; แม้ต้องลองปลุกซ้ำ แฮนเดิลก็ยังใช้ได้
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // `Rc<Cell>` สองตัวทำให้ future เป็น `!Send`; ทั้งคู่
      // สร้างและใช้บน working core เท่านั้น ไม่เคยอยู่บน calling thread.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ปลด worker thread ที่ suspend ให้ loop ของมันเห็น stop flag
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// กระจาย socket จำลองด้วย quadratic random selection แล้วตรวจ load release.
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

  // คอร์น 0 ทำหน้าที่ accepter: ทุก socket ถูกเลือกด้วย
  // quadratic random policy แล้ว move ผ่าน directed ring ของคอร์นเป้าหมาย.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ทุก port drain socket ที่ส่งมาที่คอร์นตัวเอง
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

  // ทิ้ง socket ที่รับไว้ จะ release guard ทั้งหมด และ load table กลับเหลือศูนย์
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

## บริบทการออกแบบ

การสื่อสารข้ามคอร์นมีแนวทางทั่วไปสองแบบ: แชร์ global queue หนึ่งอัน หรือสร้าง channel แยกสำหรับแต่ละคู่คอร์น Global queue ต้องการ global sync ยิ่งคอร์นมาก contention ยิ่งหนัก; channel แยกแยก contention ไว้ภายในคู่คอร์นนั้น แต่ memory ของ slot ใน ring `core_cnt²` อาจเกินทราฟฟิกจริงมาก `hio_mesh` คงคุณสมบัติ lock-free ของ channel แยกไว้ โดยเลื่อน slot allocation ไปจนถึงครั้งแรกที่เขียน ค่าคงที่คือ ring header `core_cnt²` อันและ wake gate `core_cnt` อัน ส่วนค่าจริงจะเติบโตตามจำนวนคู่ directional ที่ active คู่คอร์นที่ว่างไม่ allocate slot และไม่เกิด cache-line contention.

การออกแบบ sleep-edge เน้นความไม่สมมาตรของต้นทุนทั้งสองฝั่ง producer บนข้อความแต่ละอันทำเพียง `light_barrier` ครั้งเดียวและอ่านสถานะครั้งเดียว ถ้าเป้าหมายเป็น `CORE_RUNNING` หรือ `CORE_NOTIFIED` จะไม่เกิด system call; consumer ทุกครั้งที่ suspend ทำ `heavy_barrier` ครั้งเดียว และใช้ queue re-check หลังเข้าสถานะ sleep ปิด lost-wake window เฉพาะ producer ที่ claim จาก `CORE_SLEEPING` ไป `CORE_PENDING` เท่านั้นที่เรียก backend wake หลัง backend รับจึง publish `CORE_NOTIFIED`; ถ้าล้มเหลวจะคืน `CORE_SLEEPING` notification ของ producer ถัดไปจะเริ่ม wake ใหม่ producer ที่ชน `CORE_PENDING` ในทาง claim จะรอให้ตั้งหลักก่อนจึงตัดสินใจ จึงไม่เกิด edge ที่ "claim แล้วแต่ไม่เคยส่งถึง" กลับถูกนับว่าแจ้งแล้ว gate แต่ละคอร์นถูก padding cache-line แยกกัน notification ของ producer หนึ่งจะไม่ทำให้ sleep state ของคอร์นข้างเคียง invalidate.

การวาง socket ใช้การสุ่มเลือกสองครั้ง (power-of-two choice): อ่าน relaxed counter ของคอร์สองตัวแล้วเลือกตัวที่เบากว่า ไม่ต้องใช้ global lock และไม่ต้องการ atomic snapshot ของทุกคอร์ Counter ของ `CoreLoadTable` แยกอิสระ ผลการเลือกเป็นเพียง placement hint ไม่ใช่ synchronization point; ความถูกต้องจริงรับประกันโดย `OwnedConnGuard` เมื่อ ring เต็ม, cancel หรือ close จะ rollback การจองหนึ่งครั้งอย่างแม่นยำเมื่อ envelope ถูก drop State ของ selector อยู่กับพอร์ตในคอร์ท้องถิ่น `PowerOfTwo` และ `RoundRobin` เป็น O(1), `LeastLoaded` เป็น O(n) scan
