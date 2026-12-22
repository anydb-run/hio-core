# hio_buf

ชั้นพื้นฐานบัฟเฟอร์ของ hio runtime จัดเตรียม aligned storage, compact view, non-atomic local owner, page-aligned page block pool และ box-free read/write combiner สำหรับ event loop แบบคอร์เดี่ยว

คำสั่ง read/write แบบ completion ระหว่างที่ kernel ถือบัฟเฟอร์อยู่ ฝั่ง user-space ไม่สามารถทิ้ง exclusive pointer ไว้ได้ และเมื่อกลับคืนมาแล้วบัฟเฟอร์ต้องส่งคืนในสภาพเดิม `hio_buf` คอยน์ constraint เหล่านี้เป็น type: ที่อยู่ (address) เสถียรตลอด lifecycle, ownership ส่งมอบเป็นก้อนแล้ว reconstruct ใหม่, การ fail หรือ cancel ไม่ leak allocation

## การประเมินประสิทธิภาพ

${ ./bench.md }

## คุณสมบัติหลัก

- การส่งมอบไม่เหลือ alias: token ถือ ownership ของ block ทั้งก้อน ระหว่างที่ kernel ใช้งานไม่มี dangling reference.
- ที่อยู่มีเสถียร: inline payload ถูกระดับสูงเป็น shared block ก่อนส่งมอบให้ kernel การย้าย token ไม่ทำให้ pointer หมดความถูกต้อง.
- View แบบกระชับ: offset ใช้ `u32` เก็บ การตัดแบ่งซ้ำไม่มีการจัดสรรใหม่.
- การนับแบบไม่ใช้ atomics: ใช้จำนวนเต็มธรรมดาใน single-core เพื่อรักษาจำนวน owner ลดคำสั่ง atomic.
- Compact mutable owner: `LocalBufMut` ใช้ tagged `Backing` บีบ "raw allocation" กับ "shared header" ให้เหลือ 32 ไบต์ การ reclaim ด้านหน้าไม่ต้องมีฟิลด์ base address แยกต่างหาก
- Single-allocation freeze: `LocalBufMut::with_shared_cap` จัด allocation ให้ header กับ payload ตรง ๆ จากนั้น `freeze` แค่ส่งมอบ header ที่มีความอยู่แล้ว ไม่ต้อง allocation รอบที่สอง
- Statistics ของ active block: `BufPool::total_live_block_cnt` สรุปจำนวน block ที่ใช้จริงใน 5 ขนาด class
- การพูลแบบ zero-copy: การ freeze จะโอนเฉพาะสิทธิ์การเป็นเจ้าของเท่านั้น บล็อกจะถูกคืนเมื่อมุมมองสุดท้ายถูกปล่อย ส่วนหัวจะถูกแคชและนำกลับมาใช้ใหม่ภายในพูล การ freeze ในสภาวะคงที่ไม่มีการจัดสรร
- แฮนเดิลพูลแบบกระชับ: `PooledBuf` และ `ManagedBuf` มีขนาดคงที่ 24 ไบต์ ความยาว ระดับ และตัวระบุสล็อตจะถูกบีบอัดไว้ใน `u32` เดียวกัน
- การ reclaim เมื่อว่าง: ตัดสินใจตาม high-watermark ของ active ว่าจะ unmap หรือ discard resident page ในที่.
- Unified page size: `page_byte` อ่าน base page ของ process, `io_align` เอาค่า max ระหว่าง base page กับ `ALIGN_4K`, `page_round_up` / `page_round_down` ใช้สำหรับ page block mapping กับ reclaim span; 16 KiB page บน Apple Silicon จะไม่ถูกมองว่าเป็น 4 KiB
- ล้มเหลวไม่สูญบัฟเฟอร์: คอมโพไซเซอร์ส่งกลับ error พร้อมบัฟเฟอร์.
- Default `no_std` + `alloc`: compile ได้ทั้งบน target ที่ไม่มี OS, `std` เพิ่มแค่ error conversion ของ standard library

## โครงสร้างไฟล์

- `src/lib.rs`: การ export โมดูล type ทุกตัวที่ public นำเข้าจาก crate root.
- `src/error.rs`: `BufError` และการแปลงเป็น `io::Error`.
- `src/sys.rs`: system call ส่วนตัวกับ page size cache, huge page hint, page block mapping กับ free, discard ของ resident page
- `src/raw.rs`: `IoPair`
- `src/aligned.rs`: `ALIGN_4K` และ `AlignedBuf`.
- `src/slice.rs`: `Slice` และ trait ขยายการตัดแบ่งฝั่งอ่าน/เขียน `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`、`LocalBufMut` และโทเคน `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` และ `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` กับ `ManagedBuf` สำหรับ managed receive buffer ของ network backend; `new` parse `buf_len` เป็น size class ตอน construct แล้ว cache ไว้, `acquire` ใช้ขนาดนั้น borrow block ตรง ๆ, เกินขนาดสูงสุดจะรายงาน unsupported
- `src/comb.rs`: trait คอมโพไซเซอร์ทั้งสี่ พร้อม `copy_managed` และ `copy_managed_pooled`.
- `examples/buf_basic.rs`: ตัวอย่างครบถ้วนที่รันได้.

## การใช้งานและอินเทอร์เฟซ

```rust
//! เดินหน้า core ของ `hio_buf`: aligned storage กับ compact view, non-atomic local owner,
//! page-aligned page block pool, และ lending-based stream combiner,
//! ขับเคลื่อนโดย single-file executor แบบง่าย บน shard-based simulated transports ทั้งหมด

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// ขับ `fut` บน thread ปัจจุบันจนเสร็จ
///
/// simulated transport แต่ละตัวด้านล่างจบโดยไม่นอนรอ wake; busy loop รอบเดียวพอ
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// แหล่ง shard: `read` หนึ่งครั้งส่งมอบไม่เกิน `frag` ไบต์
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: การคัดลอกด้านล่างจะเริ่มต้นค่า `0..take` พอดี และ `set_len` จะเผยแพร่ช่วงเดียวกัน
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: ตั้งแต่ `pos` ใน payload มี byte ที่อ่านได้ `take` ตัว,
    // บัฟเฟอร์ปลายทางถือ `buf_cap()` byte ที่เขียนได้
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: การ copy ข้างต้นเพิ่ง initialize `take` byte แรก
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// ปลายทาง shard: `write` หนึ่งครั้งรับไม่เกิน `frag` ไบต์
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: หลัง split บัฟเฟอร์ owned แต่ละตัว map กับ entry ที่ valid,
      // `take` ยังอยู่ในช่วงที่อ่านได้
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` เป็นโทเค็นเดียวที่ยังไม่ได้คืนค่าในการเรียกครั้งนี้。
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// แหล่ง managed: `fill_buf` ปล่อย window ไม่เกิน `frag` ไบต์
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // aligned storage กับ compact view. `slice_mut` เปิด writable window,
  // `read_exact` เติม, `into_inner` คืน owner, จากนั้น `slice`
  // อ่าน initialized prefix โดยไม่ต้อง allocation รอบสอง
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // บัฟเฟอร์ owned สองตัวรวมเป็น scatter-gather vector ตัวเดียวสำหรับเรียกเดียว
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // local owner. frozen prefix กับ frozen tail แบ่งปัน allocation เดียว,
  // slice ไม่เกิด copy; block ถูก reclaim เมื่อกลายเป็น sole owner
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // page block pool. Take block ขนาด class เล็กสุดที่พอ, เติมด้วย shard read แล้ว freeze โดยไม่ copy;
  // เมื่อ frozen view drop แล้ว block ถูกคืน; idle page block area ถูก unmap ใน trim ถัดไป
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // lending combiner. `read_exact` เติม shard source, `write_all` ระบาย shard destination,
  // `copy_managed_pooled` ให้ window ของ managed reader ไหลผ่าน pooled block เดียวกัน
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

ดูตัวอย่างที่ทำงานได้สมบูรณ์ได้ที่ [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs)

## อินเทอร์เฟซ

### การจัดเก็บแบบ aligned

ที่อยู่เริ่มต้นของ `AlignedBuf` จัดให้ตรงตาม `ALIGN_4K` (4096 ไบต์) struct ใช้ 24 ไบต์ ใช้สำหรับการอ่าน/เขียนโดยตรง ครอบครอง allocation ทั้งก้อน ย้ายข้าม thread ได้ แต่ไม่แชร์ writable byte.

- `try_with_cap` / `with_cap`: จัดสรร `cap` ไบต์ ความยาวที่มองเห็นเป็นศูนย์ ถ้า layout ไม่สามารถแทนได้ ตัวแรกคืน `BufError::CapOverflow` ตัวหลัง panic โดยตรง.
- `with_zeroed`: จัดสรร `cap` ไบต์และ initialize เป็นศูนย์ ความยาวที่มองเห็นเท่ากับ capacity.
- `from_slice`: จัดสรรและคัดลอก `src` ความยาวที่มองเห็นเท่ากับความยาวของ slice.
- `cap` / `len` / `is_empty`: capacity, ความยาวที่มองเห็น และตรวจว่าง.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ที่อยู่ไบต์แรกและ prefix ที่มองเห็น.
- `clear` / `truncate` / `set_len`: ซ่อนไบต์ทั้งหมด ตัดทอน ปรับความยาวที่มองเห็นได้; `set_len` เป็น `unsafe` ผู้เรียกต้องรับประกันว่าความยาวใหม่ไม่เกินความจุ

ค่าว่างใช้ dangling pointer ที่ที่อยู่ `ALIGN_4K`, zero-length slice ยังถือว่าถูกต้อง; `Deref`, `AsRef` และ `AsMut` ชี้ไปที่ prefix ที่มองเห็นทั้งสิ้น `IoBuf` token คือที่อยู่, capacity และความยาว, `IoBufMut` ส่ง capacity ทั้งช่วงให้ kernel ด้วย.

### View แบบกระชับ

`Slice<B>` เก็บ `start..end` บนบัฟเฟอร์ชั้นล่าง, offset สองตัว compress เป็น `u32`, `Slice<Vec<u8>>` บน target 64 บิตได้ ровно 32 ไบต์, บน target 32 บิตได้ 20 ไบต์, slice ซ้ำไม่ allocation

- `Slice::new` / `new_mut`: ตรวจสอบ range ตาม initialized prefix และ writable capacity ตามลำดับ ถ้าเกินขอบเขตคืน `BufError::SliceOutOfBound`, ถ้า end offset ไม่เก็บได้ใน `u32` คืน `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: นำคืนหรือ borrow owner, สองตัวหลังจะออกจาก view.
- `start` / `end` / `range`: offset เทียบกับ buffer ชั้นล่างของ view.
- `flatten`: รวม view สองชั้นเป็นชั้นเดียว, offset คำนวณเทียบกับบัฟเฟอร์ชั้นนอกสุด
- `IoBufExt::try_slice` / `slice`: ตัด view สำหรับ buffer แบบ read-only แต่ละตัว, `slice` จะ panic ถ้าเกินขอบเขต.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ตัด writable view สำหรับ buffer แบบ writable แต่ละตัว.

`Slice` implement `IoBuf`, `IoBufMut` และ `SetLen`: ตอน deconstruct ย้าย base address ไปที่จุดเริ่มต้นที่มองเห็น, token ถือ allocation ทั้งก้อน, ตอน reconstruct สร้าง view เดิมตาม token.

### Vector สองเซกเมนต์

`IoPair<A, B>` คือ pair ของ buffer สองตัว, field เป็น public, ส่งมอบสองเซกเมนต์ได้ในการเรียกเดียว.

- `new` / `into_inner`: encapsulate และนำคืน owner ทั้งสอง.
- `IoVecBuf`: `vec_len` คงที่ 2, `total_len` คือผลบวกของความยาว initialized ทั้งสอง, `into_raw_vec` เขียนได้ไม่เกินสอง entries.
- `IoVecBufMut`: `total_cap` คือผลบวกของ capacity ทั้งสอง, `into_raw_mut_vec` เขียน writable entries ได้ไม่เกินสอง, `set_vec_len` เติมเซกเมนต์แรกให้เต็มก่อนจึงจัดสรรเซกเมนต์ที่สอง.

หลัง deconstruct buffer ตัวแรก guard จะถือ token ไว้ก่อน ถ้าตัวที่สอง panic ตอน deconstruct guard จะกู้ตัวแรกคืน ไม่รั่วและไม่ double-free.

### Local ownership

`LocalBuf` และ `LocalBufMut` ผูกกับ core เดียว, refcount อยู่ใน `Cell<u32>`, type ถูกทำเครื่องหมายว่าไม่ `Send` และไม่ `Sync`.

`LocalBuf` มีวิธีจัดเก็บสามแบบ: เพย์โหลดที่ไม่เกิน `INLINE_CAP` (23 ไบต์) เก็บไว้ภายในค่า; เพย์โหลดแบบสแตติกยืม `&'static [u8]`; เพย์โหลดที่ใหญ่กว่านั้นใส่ไว้ในบล็อกที่ใช้ร่วมกัน บล็อกที่ใช้ร่วมกันมีสองแบบส่วนหัว: บล็อกปกติวาง `RcShared` ขนาด 16 ไบต์ไว้ในที่จัดสรรร่วมกับเพย์โหลด ส่วนหัวแบบแยก `DetachedShared` จัดสรรแยกต่างหาก ชี้ไปยังบล็อกดิบที่มีขนาดพอดี มีเพียง `LocalBuf` ที่อิมพลีเมนต์ `Clone`: เพย์โหลดแบบอินไลน์ถูกคัดลอกทีละไบต์ เพย์โหลดแบบสแตติกใช้ร่วมกัน บล็อกที่ใช้ร่วมกันเพิ่มขึ้นหนึ่ง

`LocalBuf` อิมพลีเมนต์ `Deref<Target = [u8]>` และ `AsRef<[u8]>` ส่วน `LocalBufMut` เพิ่ม `DerefMut` และ `AsMut<[u8]>` เข้าไปอีก

- `INLINE_CAP`: ขีดจำกัดเพย์โหลดแบบอินไลน์ เป็นค่าคงที่ 23
- `new` / `from_static`: ค่าว่างไม่จัดสรร, static payload ไม่คัดลอก.
- `copy_from_slice`: คัดลอกข้อมูลที่เก็บไปใส่ในค่าแบบอินไลน์หรือบล็อกแชร์แบบธรรมดา
- `from_vec`: ข้อมูลที่ขนาดไม่เกิน `INLINE_CAP` จะถูกคัดลอกเป็นแบบอินไลน์ ข้อมูลที่ใหญ่กว่าจะเข้าครอบครองการallocate heap ของ `Vec` โดยตรง โดยไม่ต้องคัดลอกหรือจัดสรรใหม่ ส่วนเวกเตอร์ว่างจะถูกจัดการแบบคัดลอกธรรมดาและทำการคืนหน่วยความจำด้วยตนเอง
- `len` / `is_empty` / `as_slice`: ไบต์ที่มองเห็น.
- `slice`: inline payload คัดลอกเป็น inline value ใหม่, static และ shared block แชร์แบบ zero-copy, shared block เพิ่ม ref count ก่อนแล้วจึงเลื่อน pointer.
- `split_to` / `split_off`: แบ่งไบต์ที่มองเห็นเป็นสองส่วนที่ตำแหน่งที่กำหนด, shared block เพิ่ม ref count และเลื่อน pointer เท่านั้น, inline payload คัดลอกใน situ.
- `try_into_mut`: จะสำเร็จก็ต่อเมื่อข้อมูลที่เก็บเป็นบล็อกแชร์แบบธรรมดาหรือบล็อกแบบเฮดเดอร์แยกและ `ref_cnt == 1` เท่านั้น หากเป็นแบบอินไลน์ แบบสแตติก มีเจ้าของอื่นอยู่ หรือเป็นบล็อกจากพูล จะถูกส่งคืนไปเหมือนเดิม บล็อกแบบเฮดเดอร์แยกจะตัดการเชื่อมโยงกับเฮดเดอร์ในพร้อมกัน และสลับกลับเป็นบัฟเฟอร์ที่เขียนได้แบบไม่มีเฮดเดอร์ตามไบเซสและขนาดดั้งเดิม เมื่อสำเร็จ หาก `len > 0` จะสามารถเขียนได้ตั้งแต่ `ptr` ถึงท้ายบล็อก หาก `len == 0` จะทำการคืนหน่วยความจำของพรีฟิกซ์โดยตรง

`IoBuf::into_raw` ของ `LocalBuf` จะยกระดับ inline payload ที่ไม่ว่างเป็น shared block ก่อน การย้าย token ไม่ทำให้ที่อยู่ที่ยกให้ kernel หมดความถูกต้อง; empty inline คืน dangling address ที่ความยาวเป็นศูนย์ token `LocalRaw` ถือค่าเดิมครบถ้วน, `from_raw` นำคืนโดยตรง.

`LocalBufMut` ไม่มีเส้นทางแบบอินไลน์และไม่ implements `Clone`: `with_cap` เมื่อ `cap > 0` จะจัดสรรบล็อกข้อมูลดิบที่ไม่มีเฮดเดอร์ขนาดเท่ากับ `cap` ไบต์พอดี โดยไม่เพิ่มเฮดเดอร์ใดๆ ดังนั้นคำขอขนาด 4 KiB จะตรงกับ class ขนาด 4 KiB ของ allocator พอดี ส่วน `cap == 0` จะไม่ทำการallocate เช่นเดียวกับ `new` การทำลายแบบเฉพาะเจ้าของจะคืนหน่วยความจำของบล็อกข้อมูลดิบโดยตรง

- `new` / `with_cap` / `with_shared_cap`: สร้างค่าที่ว่างเปล่า จัดสรรบล็อกดิบขนาดพอดี `cap` ไบต์ หรือจัดสรรส่วนหัวที่ใช้ร่วมกันกับเพย์โหลดในครั้งเดียว เพื่อให้ `freeze` ที่ตามมาส่งต่อได้โดยตรง
- `len` / `cap` / `is_empty` / `remaining_mut`: ความยาวที่มองเห็น, capacity, ตรวจว่าง และ writable ที่เหลือ.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: อ่าน/เขียนไบต์ที่มองเห็นและปรับความยาว, `set_len` เป็น `unsafe`.
- `clear`: ซ่อนไบต์ทั้งหมด และเมื่อเป็นเจ้าของเพียงรายเดียว จะนำพรีฟิกซ์ว่างที่ต้นบล็อกกลับมาคิดเป็นความจุ ส่วนบล็อกแบบเฮดเดอร์แยกจะตัดการเชื่อมโยงกับเฮดเดอร์พร้อมกัน และสลับกลับสู่สถานะที่ไม่มีเฮดเดอร์
- `reserve`: หากความจุที่เหลือเพียงพอจะไม่ทำการallocate หากเป็นเจ้าของเพียงรายเดียวและบล็อกทั้งหมดมีขนาดเพียงพอ จะย้ายพรีฟิกซ์กลับไปไว้ที่ต้นบล็อกและคืนหน่วยความจำของพรีฟิกซ์ นอกเหนือจากนั้นจะจัดสรรบล็อกข้อมูลดิบใหม่ โดยเลือกความจุเป็นค่าสูงสุดระหว่าง `len + additional` `GROW_MIN` (64) และความจุเดิมคูณสอง จากนั้นจึงคัดลอกพรีฟิกซ์
- `put_slice` / `put_u8`: สำรองพื้นที่ก่อนแล้วจึง append.
- `split_to_frozen` / `freeze`: ทำการฟรีซไบต์ `at` แรกหรือทั้งหมดเป็น `LocalBuf` แบบอ่านอย่างเดียว ซึ่งใช้บล็อกเดียวกันกับค่าที่แก้ไขได้และไม่มีช่วงที่ทับซ้อนกัน บล็อกที่ไม่มีเฮดเดอร์เมื่อถูกแชร์ครั้งแรกจะเพิ่มเฮดเดอร์แบบแยกเข้าไป การทำงานของ `freeze` สำหรับข้อมูลที่ขนาดไม่เกิน `INLINE_CAP` จะเปลี่ยนเป็นคัดลอกเป็นแบบอินไลน์และคืนหน่วยความจำของบล็อกข้อมูลดิบ

`LocalMutRaw` คือ token ที่ส่งให้ kernel; `into_raw` ของ `LocalBufMut` ส่ง visible prefix, `into_raw_mut` ส่ง capacity ทั้งช่วง.

### Page size กับ alignment

`ALIGN_4K` (4096) เป็นแค่ minimum alignment สำหรับ direct I/O, ไม่เท่ากับ kernel base page: base page บน Apple Silicon คือ 16 KiB, arm64 Linux บางตัวคือ 64 KiB. Mapping length ของ `PageArena`, reclaim span ของ `discard_range` และ offset ของ `F_NOCACHE`/direct write ของ backend ต้องคำนวณตาม base page ทั้งหมด

- `page_byte`: base page ของ process ปัจจุบัน, บน Unix ใช้ `sysconf(_SC_PAGESIZE)`; `feature = "std"` ใช้ `OnceLock` cache แค่ครั้งเดียว, build แบบ `no_std + alloc` query ทุกครั้ง ไม่ใช้ `OnceLock`; Windows, Miri กับ bare metal fallback เป็น `ALIGN_4K`
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O กับ descriptor-level uncached transfer ใช้ granularity นี้ร่วมกัน
- `page_round_up` / `page_round_down`: round up/down ของ length ไปที่จำนวนเต็ม base page; overflow ตอน round up จะ saturate เป็น `usize::MAX`, ตอน allocate จริง layout check จะ reject อยู่ดี
- `PageArena`: `try_new` round up capacity ไปที่จำนวนเต็ม base page, `len` เป็น multiple ของ base page เสมอ; `discard_range` ย่อเข้าในไปจำนวนเต็ม base page เท่านั้น, cross-page range จะไม่กระทบ sub-page data ที่ยัง alive

### Page block pool

`SizeClass` คือ block size ห้าระดับ, `CLASS_CNT` คือ 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` คือ 1, 2, 4, 16 และ 64 KB ตามลำดับ.
- `block_per_arena`: สามระดับแรก 64 block ต่อ page-block arena, `K16` 32 block, `K64` 16 block.
- `arena_byte_len`: block size คูณจำนวน block เป็นหลายเท่าของ 4KB เสมอ.
- `for_size`: ระดับที่เล็กรับขนาดนั้นได้ ถ้าเป็นศูนย์หรือเกิน 64 KB คืน `None`.

`PoolCfg` กำหนด reclaim policy, `new` โดย default ไม่กัก page-block arena, reclaim ได้หลัง idle สอง tick ติดกัน.

- `with_min_keep_arena` / `min_keep_arena`: จำนวนขั้นต่ำของ page-block arena ที่กักไว้เมื่อแต่ละระดับว่าง.
- `with_idle_tick_min` / `idle_tick_min`: จำนวน tick ติดต่อกันที่ว่างก่อนจะอนุญาตให้ reclaim.

`BufPool` ถือพื้นที่บล็อกเพจห้าระดับภายในแกนเดี่ยว แต่ละพื้นที่บล็อกเพจถูกแมปจากเคอร์เนลโดยตรง และสถานะของบล็อกถูกบีบอัดลงใน bitmap `u64`: บิตความพร้อมใช้ของ 64 พื้นที่บล็อกเพจแรกถูกเก็บแบบอินไลน์บนบัก ส่วนที่เหลือจะถูกเก็บไว้ใน bitmap เสริม การจัดสรรและการคืนบล็อกเป็นเส้นทางร้อนแบบอินไลน์ เมื่อทำการคืน บิตความพร้อมใช้จะถูกเขียนก็ต่อเมื่อพื้นที่บล็อกเพจเปลี่ยนจากเต็มทั้งหมดเป็นมีบล็อกว่างเท่านั้น กรณีอื่นๆ จะไม่มีการแตะต้อง bitmap สถานะของบักถูกจัดเก็บไว้ใน `UnsafeCell` โดยในแต่ละการทำงาน จะทำการยืมแบบเฉพาะเจาะจงเพียงครั้งเดียวภายใน call เดียวกันแล้วสิ้นสุดทันที ทำให้ไม่เกิดการแย่งชิงการยืม และไม่ต้องแบกรับการตรวจสอบเวลาทำงานของ `RefCell` `handle_cnt` ถูกวางไว้ที่ฟิลด์แรกของโครงสร้าง ซึ่งใช้แคชไลน์แรกร่วมกับการนับของ `Rc` และฟิลด์ร้อนของบักแรก เส้นทางการคืนบล็อกจะอ่านค่านี้ก่อน แล้วจึงตัดสินใจว่าจะแตะต้องสถานะว่างหรือไม่

- `new` / `with_cfg` / `cfg`: สร้าง pool และอ่านหรือตั้งค่า policy.
- `alloc` / `alloc_for`: ขอ block ของระดับที่กำหนดหรือระดับที่เล็กรับขนาดได้, ตัวหลังคืน `None` ถ้าเป็นศูนย์หรือเกินขนาด.
- `trim_idle_rss`: รับค่าเวลาแบบนาโนวินาทีที่เพิ่มขึ้นต่อเนื่อง ประมาณค่าระดับสูงสุดด้วยค่าเฉลี่ยเคลื่อนที่แบบถ่วงน้ำหนักเลขชี้กำลังแบบจำนวนเต็ม ยกเลิกการแมปบล็อกหน้าที่ว่างหรือทิ้งหน้าที่คงที่ ณ ที่นั้น พร้อมกันนี้ปล่อยส่วนหัวที่ freeze ซึ่งถูกแคชไว้ และคืนค่าจำนวนที่นำกลับมาใช้ใหม่
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: บล็อกที่ยังใช้งานอยู่ระดับเดียวหรือทั้งหมด พื้นที่บล็อกที่แมปแล้ว และจำนวนไบต์ที่แมปแล้ว
- Clone เพิ่ม handle count เท่านั้น; เมื่อ handle สุดท้ายถูกปล่อย page-block arena ที่ว่างทั้งหมดจะถูก unmap ทันที, arena ที่ยัง active จะปล่อยเองเมื่อ block สุดท้ายถูกคืน.
- `PoolInner` ใช้งาน `ReclaimHook`，`on_reclaim` ของ `BufPool` ส่งต่อให้ `trim_idle_rss`；เกณฑ์ของ `has_reclaim` สอดคล้องกับส่วนเกินสภาวะคงที่ของ `trim_idle_rss`，บล็อกเพจที่อยู่ในสภาวะคงที่และได้ทิ้งหน้าประจำไปแล้วไม่เข้าข่ายเรียกคืนได้，ลูปอีดเดิลสามารถหลับลึกได้。
- `reclaim_weak`: คืนค่า `Weak<dyn ReclaimHook>` ที่ bind กับ shared pool state; hook มี lifetime เท่ากับ page block area, driver ตอน register reclaim hook ไม่ต้องถือ `Rc<BufPool>` ที่ทำมาเพื่อ `Weak` อย่างเดียวอีก

`PooledBuf` คือ writable block ที่ยืมมา, drop, freeze หรือ release token จะคืน block กลับ page-block arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ความยาวที่มองเห็น, block size, ระดับ และการปรับความยาว.
- `as_slice` / `as_mut_slice` / `set_len`: ไบต์ที่มองเห็นและการปรับความยาวแบบ `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: มุมมองที่ยังไม่ได้เริ่มต้นของทั้งบล็อกและที่อยู่ของไบต์แรก ไม่ได้รับผลกระทบจากการตัดทอนด้วย `len`; ผู้เรียกที่ต้องการรักษา headroom/tailroom ยังสามารถเข้าถึงออฟเซ็ตใดๆ ได้โดยตรงเมื่อ `len` เป็นศูนย์ โดยไม่ต้องแคชที่อยู่ฐานเอง `as_uninit_mut` เป็นเมธอด `unsafe` ผู้เรียกต้องรักษาส่วนหน้าที่มองเห็นให้อยู่ในสถานะเริ่มต้นแล้ว
- `open_mut`：ขยายความยาวที่มองเห็นได้ตามต้องการไปจนถึง `offset + need` และคืน slice ที่เขียนได้ โดยข้ามการเติมศูนย์ซ้ำในบล็อกที่เริ่มต้นใช้งานเต็มทั้งบล็อกแล้ว; เติมศูนย์พื้นที่ส่วนท้ายที่ยังไม่เขียนตามต้องการเฉพาะเมื่อเคยทำให้ความหมายของทั้งบล็อกเสียหายจากการเขียนผ่านมุมมองที่ยังไม่เริ่มใช้งาน
- `freeze`: freeze ไบต์ที่มองเห็นให้เป็น `LocalBuf` และเปลี่ยนส่วนหัวเป็นส่วนหัวบล็อกที่มี callback สำหรับปล่อยทรัพยากรแบบกำหนดเอง; ส่วนหัวจะดึงมาจากแคชภายในพูล และเมื่อมุมมองสุดท้ายถูกทำลายจะคืนและแคชกลับ การ freeze และการปล่อยในสภาวะคงที่ต่างไม่มีการจัดสรร แม้แฮนเดิลพูลทั้งหมดถูกปล่อยแล้ว บล็อกก็ยังถูกคืนกลับไปยังบล็อกหน้าที่ถูกต้อง ค่าว่างจะถูกคืนโดยตรง
- implement `IoBuf`, `IoBufMut` และ `SetLen`; token `PooledRaw` ถือ block ทั้งก้อน.

### คอมโพไซเซอร์

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` และ `WriteAtRentExt` auto-implement สำหรับ stream ที่ตรงกันทุกตัว, คืน native `impl Future`, ไม่ boxing.

- `read_exact`: เติมข้อมูลให้เต็มช่วง `0..buf_cap()` ในรอบแรกจะส่งมอบบัฟเฟอร์ให้กับ stream โดยตรง โดยไม่ห่อหุ้มด้วย `Slice` หากเติมเต็มแล้วจะคืนค่าทันที จะมีวงจรอ่านต่อเนื่องก็ต่อเมื่อมีการอ่านเพียงบางส่วนหรือเกิด `Interrupted` เท่านั้น หากความจุเป็นศูนย์จะสำเร็จทันที หากเกิน `u32::MAX` จะถูกปฏิเสธก่อนการส่งมอบ หากแหล่งข้อมูลจบก่อนเวลาอันควรจะรายงาน `UnexpectedEof` หาก stream ปรับลดขนาดบัฟเฟอร์จะรายงาน `InvalidData`
- `write_all`: เขียนพรีฟิกซ์ที่ได้รับการกำหนดค่าทั้งหมด ในรอบแรกจะส่งมอบบัฟเฟอร์โดยตรงเช่นกัน หากเขียนเสร็จในครั้งเดียวจะคืนค่าทันที หากผู้รับไม่ยอมรับไบต์ใดเลยจะรายงาน `WriteZero`
- `write_vec_all`: write vector ทั้งหมดตาม `total_len`, หลัง partial write cursor ภายในจะ mask accepted bytes, รอบถัดไปเริ่มจากตำแหน่งที่ถูกต้อง; คืนค่า `(result, accepted bytes, original vector)`, fail ก็ให้ written prefix ด้วย ผู้เรียกใช้ตัดสินใจได้ว่า replay ทั้งหมดได้หรือไม่
- `write_pair_all`：ส่งบัฟเฟอร์สองส่วนในครั้งเดียวผ่าน `IoPair`；หากเลเยอร์ขนส่งไม่ยอมรับไบต์ใด ๆ และปฏิเสธการเขียนกระจายรวมด้วย `Unsupported`，จะถอยกลับอัตโนมัติเป็น `write_all` แบบลำดับสองครั้ง และส่งคืนบัฟเฟอร์ทั้งสองอย่างเดิม。
- `read_exact_at`: อ่านแบบ positioned ต่อเนื่องจาก `off` ด้วย `&self`, offset เลื่อนตาม progress; ถ้าผลรวม offset เกิน `u64` report `BufError::OffsetOverflow`.
- `write_all_at`: เขียนคำนำหน้าที่เริ่มต้นแล้วทั้งหมดโดยระบุตำแหน่งด้วย `&self` อนุญาตให้เขียนช่วงที่ไม่ทับซ้อนกันบนแฮนเดิลเดียวกันพร้อมกันได้

เมื่อ method แต่ละตัวเกิด error บัฟเฟอร์จะถูกส่งกลับพร้อม error.

### Managed copy

`copy_managed` และ `copy_managed_pooled` เขียน window ที่ managed reader ยืมแต่ละครั้งเข้า writer, window ถูกคัดลอกเข้า staging ก่อน, แล้ว `consume` เพื่อ retire, จากนั้นจึงส่ง write, ดังนั้นการเขียนจึงไม่ borrow ring buffer ของ reader.

- ทั้งสองใช้ loop เดียวกัน: stash capacity ไม่พอ window ปัจจุบันถึงจะ re-acquire ไม่งั้น reuse; window raw copy เข้า stash แล้ว `set_len` จากนั้น `consume` เพื่อ retire
- `copy_managed`: รอบแรก allocate headless `LocalBufMut` ขนาดคงที่ 64 KB เป็น stash
- `copy_managed_pooled`: รอบแรกขอ block ที่เล็กรับ window size ได้จาก pool, เมื่อ window ใหญ่ขึ้น upgrade ได้ถึง `K64`, เกินทุก level report `InvalidInput`; staging block มาจาก pool, ล้มเหลวหรือยกเลิกคืนโดยตรง.
- ทั้งสองคืนจำนวนไบต์ที่ writer รับ, ถ้า count เกิน `u64` report `InvalidData`.

ความแตกต่างอยู่แค่ที่ staging มาจากไหน: ตัวแรกสร้าง heap block เอง, ตัวหลัง reuse pool block.

### Features กับ compile gate

Default เปิด `std`; ปิดแล้ว compile ด้วย `#![no_std]` + `alloc`, ใช้บน target ไม่มี OS เช่น `aarch64-unknown-none`, `x86_64-unknown-none` ได้

- `default = ["std"]`: อยุ่ในพฤติกรรม host เดิม
- `std`: เพิ่มเฉพาะการแปลงเป็น `std::io::Error` และส่งต่อ `hio_trait/std` กับ `thiserror/std`
- `libc` dependency ของ Unix ปิด default features, build แบบ `--no-default-features` `#![no_std]` จึงใช้

ไม่มี `std`, `BufError` convert เป็น `hio_trait::IoError` ได้เหมือนเดิม, แค่ `std::io::Error` conversion ที่ถูก gate; bare metal target, page block allocation ผ่าน global allocator's `alloc_zeroed`, free ผ่าน `dealloc`, `discard_chunk` คืน `false`

### Error

`BufError` มี 3 variant: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` กับ `OffsetOverflow { off, delta }`. เปิด `std` แล้ว convert เป็น `io::Error` mapping ทั้งหมดไป `InvalidInput`; ทุก feature combination convert เป็น `hio_trait::IoError` ได้

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
