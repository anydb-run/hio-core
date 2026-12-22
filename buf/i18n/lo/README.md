# hio_buf

hio ສ່ວນຫຼັກຂອງ buffer ໃນ runtime, ໃຫ້ບໍລິການ aligned storage, compact view, non-atomic local owner, page-aligned block pool, ແລະ box-free read/write combinator ໃຫ້ single-core event loop.

ການເອີ້ງ read/write ແບບ completion, ໃນໄລຍະທີ່ kernel ກຳລັງຮັກສາ buffer ດ້ວຍ, user-space ບໍ່ສາມາດຮັກສາ exclusive pointer ໄດ້, ເມື່ອກັບຄືນມາ buffer ກໍຕ້ອງຍາກຄືເກົ່າ. `hio_buf` ຈັບ constraint ເຫຼັງເປັນ type: address ລະດຶ່ງຢູ່ໃນ lifecycle, ownership ເຊື່ອງທັງໝົດແລ້ວຮ່າງໃໝ່, ວິຈາຍ ຫຼື cancel ບໍ່ leak allocation.

## การประเมินประสิทธิภาพ

${ ./bench.md }

## ລັກສະນະຫຼັກ

- ການ hand over ບໍ່ມີ alias ເຫຼືມ: token ດຶງຖື ownership ທັງໂຕ, ໃນລະຫວ່າງ kernel ໃຊ້ບໍ່ມີ dangling reference.
- Address ຢູ່ໄໝດຽວ: inline payload ຖືກ promote ເຂົ້າ shared block ກ່ອນ hand over ໃຫ້ kernel, move token ບໍ່ເຮັດໃຫ້ pointer ແຕກ.
- Compact view: offset ແຮ່ງໃນ `u32`, ເລີ່ມ slice ອີກຄັ້ງບໍ່ຕ້ອງ allocate.
- Non-atomic count: ໃນ single-core ໃຊ້ integer ທຳມະດາບັນຊີ ownership count, ບໍ່ຕ້ອງ atomic instruction.
- Compact mutable owner: `LocalBufMut` ໃຊ້ `Backing` ທີ່ມີ tag ບັບ "raw allocation" ແລະ "shared header" ໃຫ້ຢູ່ໃນ 32 byte, frontier reclamation ບໍ່ຕ້ອງ base address field ແຍກອີກແລ້ວ.
- Single-allocation freeze: `LocalBufMut::with_shared_cap` ສະໜາມ header ແລະ payload ໃນຄັ້ງດຽວ, ຈາກນັ້ນ `freeze` ຕ້ອງໄດ້ transfer header ທີ່ມີຢູ່ແລ້ວເທົ່ານັ້ນ, ສະກັດ allocation ຄັ້ງທີສອງ.
- Active block statistics: `BufPool::total_live_block_cnt` ຫຼູດລວມຈຳນວນ block ທີ່ກຳລັງໃຊ້ງານຂອງ 5 size class.
- ການຮວບຮວມແບບບໍ່ກັອບປີ້: ການແຊ່ແຂງພຽງແຕ່ໂອນສິດເປັນເຈົ້າຂອງ, ບລັອກຈະຖືກສົ່ງຄືນເມື່ອມຸມມອງສຸດທ້າຍຖືກປ່ອຍ, ຫົວຂໍ້ຖືກເກັບໃນຄາຊພາຍໃນພຸລເພື່ອນຳໃຊ້ຄືນ, ໃນສະພາບຄົງທີ່ການແຊ່ແຂງບໍ່ມີການຈັດສັນ.
- ຕົວຈັບພຸລແບບກະທັດຮັດ: `PooledBuf` ແລະ `ManagedBuf` ມີຂະໜາດຄົງທີ່ 24 ໄບຕ໌, ຄວາມຍາວພ້ອມກັບລະດັບ ແລະ ເຄື່ອງໝາຍສະລັອດຖືກອັດເຂົ້າໃນ `u32` ດຽວ.
- Idle reclaim: ກຳນົດແຍກ mapping ຫຼື ຕັດ resident page ນາທີ່ ໂດຍກວດ active high watermark.
- Unified page size: `page_byte` ອ່ານ base page ຂອງ process, `io_align` ນຳໃຊ້ຄ່າໃຫຍ່ຂອງ base page ແລະ `ALIGN_4K`, `page_round_up` / `page_round_down` ໃຊ້ສຳລັບ page block mapping ແລະ reclaim span; page 16 KiB ຂອງ Apple Silicon ບໍ່ຖືກດັດແປງເປັນ 4 KiB.
- ຮອບ error ບໍ່ປ່ອຍ buffer: combinator ສົ່ງ error ກັບ buffer ແໜ່ງກັນ.
- Default `no_std` + `alloc`: ຕາເກືອທີ່ບໍ່ມີ OS ກໍສາມາດ compile ໄດ້, `std` ສະເໜ່ມ stdlib error conversion ເພີ່ມເທົ່ານັ້ນ.

## File layout

- `src/lib.rs`: ອອກແຈ້ງ module, type ທັງໝົດທີ່ public ຖືກ import ຈາກ crate root.
- `src/error.rs`: `BufError` ແລະ ການ convert ໄປ `io::Error`.
- `src/sys.rs`: private syscall ແລະ page size cache, huge page hint, page block mapping ແລະ release, resident page discard.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` ແລະ `AlignedBuf`.
- `src/slice.rs`: `Slice` ແລະ slicing extension trait ຕາງຝ່າງອ່ານ-ຂຽນ `IoBufExt`, `IoBufMutExt`.
- `src/local/`：`LocalBuf`、`LocalBufMut` ແລະໂທຄັນ `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` ແລະ `CLASS_CNT`。
- `src/managed.rs`: `ManagedBufPool` ແລະ `ManagedBuf`, ໃຫ້ network backend ນຳໃຊ້ managed receive buffer ຍ້ອນໃໝ່; `new` ນຳ `buf_len` ອ່ອນເປັນ size class ແລ້ວ cache ຕອນ construct, `acquire` ໃຊ້ size class ດັ່ງກ່າວເອີ້ງ block ໂດຍກົງ, ເມື່ອເກີນ maximum size class ກໍ report ບໍ່ຮັບຮອງ.
- `src/comb.rs`: combinator trait ລາຍບາດ 4, ແລະ `copy_managed` ແລະ `copy_managed_pooled`.
- `examples/buf_basic.rs`: demo ທີ່ run ໄດ້ສົມບູນ.

## ການໃຊ້ ແລະ interface

```rust
//! ຍາດ core ຂອງ `hio_buf`: aligned storage ແລະ compact view, non-atomic local owner,
//! page-aligned block pool, ແລະ rental-based stream combinator,
//! ທັງໝົດຖືກ drive ໂດຍ simple single-file executor ໃນ fragment simulation transport.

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

/// ກູ້ drive `fut` ໃຫ້ສຳເລັດ ໃນ thread ດຽວຂະນະ.
///
/// ຕາເກືອ simulation transport ທຸກຕາເກືອທ້ອງລຸ່ມບໍ່ຕ້ອງ wait ກູ້ wakeup ກໍສິ້ນສຸດ, busy loop ຕາເກືອໜຶ່ງພໍໃຊ້.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragment source: ຕາເກືອ `read` ແຫ່ງດຽວ transfer ໄດ້ສູງສຸດ `frag` byte.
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
    // ຄວາມປອດໄພ: ການກັອບປີ້ຂ້າງລຸ່ມນີ້ເຮັດໃຫ້ `0..take` ໄດ້ຮັບການເລີ່ມຕົ້ນຢ່າງພໍດີ, ແລະ ຖືກເຜີຍແຜ່ໃນຂອບເຂດດຽວກັນໂດຍ `set_len`.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: ຈາກ `pos` ໃນ payload ມີ `take` ຄິ້ນ readable byte,
    // target buffer ມີ `buf_cap()` ຄິ້ນ writable byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: ການ copy ທຽມມາກ່ອນນີ້ initialize ໄດ້ຈຳນວນ `take` byte ທຽມໄດ້.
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

/// Fragment sink: ຕາເກືອ `write` ແຫ່ງດຽວ accept ໄດ້ສູງສຸດ `frag` byte.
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
      // SAFETY: ເມື່ອ split ກຽນແລ້ວ, ຕາເກືອ owned buffer ແຕ່ລະຕາເກືອຕົ້ງຄູ່ກັບ valid entry ໜຶ່ງ,
      // `take` ຍັງຢູ່ໃນ readable range ດັ່ງກ່າວ.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ເປັນ token ທີ່ບໍ່ຖືກ restore ອັນດຽວ ໃນການເອີ້ງເຫຼັງນີ້.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` ເອີ້ງ window ທີ່ມີຈຳນວນ byte ສູງສຸດ `frag`.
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
  // Aligned storage ແລະ compact view. `slice_mut` ເປີດ writable window,
  // `read_exact` ຮັກສາ, `into_inner` ຍາກ owner ກັບຄືນ, ຈາກນັ້ນ `slice`
  // ອ່ານ initialized prefix, ບໍ່ຕ້ອງ allocate ອີກຄັ້ງ.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // ຫາ owned buffer ຫົ່ວ merge ເປັນ scatter-gather vector ຕາເກືອໜຶ່ງ, ໃຊ້ໃນການເອີ້ງທາງດຽວ.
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

  // Local owner. Frozen prefix ແລະ frozen tail ແບ່ງຫຼຸຍ allocation ຄັ້ງດຽວ,
  // slice ບໍ່ສ້າງ copy, block ຖືກ reclaim ເມື່ອກາຍເປັນ owner ອັນດຽວ.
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

  // Page block pool. ເອີ້ງ block ຕາເກືອຂະໜາດນ້ອຍສຸດທີ່ແນະ, ໃຊ້ fragment read ຮັກສາ ແລ້ວ freeze ໂດຍບໍ່ copy;
  // ເມື່ອ frozen view ກຽນ dealloc, block ຖືກຍາກກັບ, ພື້ນທີ່ page block ທີ່ idle ຈະ unmap ໃນການ trim ຄັ້ງຕໍ່ໄປ.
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

  // Rental-based combinator. `read_exact` ຮັກສາ fragment source ຫາໝົດ, `write_all` ໃຊ້ fragment sink ຫາໝົດ,
  // `copy_managed_pooled` ໃຫ້ window ຂອງ managed reader ຜ່ານ pooled block ດຽວກັນ.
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

ເບິ່ງຕົວຢ່າງສາທິດທີ່ສາມາດລັນໄດ້ຄົບຖ້ວນໄດ້ທີ່ [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Aligned storage

`AlignedBuf` ເລີ່ມຕົ້ນຂອງ address ເປັນ aligned ໂດຍ `ALIGN_4K` (4096 byte), structure ໃຊ້ 24 byte, ໃຊ້ໄດ້ອ່ານ-ຂຽນໂດຍກົງ; ມັນ hold allocation ທັງໂຕ, ສາມາດ move ລ້ານ thread, ແຕ່ບໍ່ share writable byte.

- `try_with_cap` / `with_cap`: allocate `cap` byte, visible length ເປັນ zero; ຖ້າ layout ເຮັດສະເໜີບໍ່ໄດ້, ຕົ້ນທຳອິດກັບ `BufError::CapOverflow`, ທີ່ສອງ panic ໂດຍກົງ.
- `with_zeroed`: allocate `cap` byte ແລ້ວ zero-initialize, visible length ສະບັບ capacity.
- `from_slice`: allocate ແລະ copy `src`, visible length ສະບັບ length ຂອງ slice.
- `cap` / `len` / `is_empty`: capacity, visible length ແລະ ກວດວ່າເປັນປົກກະຕິ.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: address ຂອງ byte ທຳອິດ ແລະ visible prefix.
- `clear` / `truncate` / `set_len`: ເຊື່ອງໄບຕ໌ທັງໝົດ, ຕັດຄວາມຍາວ, ປັບຄວາມຍາວທີ່ເບິ່ງເຫັນ; `set_len` ເປັນ `unsafe`, ຜູ້ເອີ້ນຕ້ອງຮັບປະກັນວ່າຄວາມຍາວໃໝ່ບໍ່ເກີນຄວາມອຸດຊະຊາດ.

ຄ່າປົກກະຕິໃຊ້ address ທີ່ເປັນ `ALIGN_4K` ທີ່ dangling, zero-length slice ຍັງ valid; `Deref`, `AsRef` ແລະ `AsMut` ທັງໝົດຊີ້ໄປ visible prefix. `IoBuf` token ເປັນ address, capacity ແລະ length, `IoBufMut` ສົ່ງ capacity ທັງໝົດໃຫ້ kernel ເພີ່ມ.

### Compact view

`Slice<B>` ຮັກສາ `start..end` ເທິ buffer ລຶ່ງໃຕ້, ຫາ offset ຖືກ compress ເປັນ `u32`, `Slice<Vec<u8>>` ໃນ 64-bit target ສະໜາມ 32 byte ສະເພາະ, 32-bit target 20 byte, slice ອີກຄັ້ງບໍ່ allocate.

- `Slice::new` / `new_mut`: ກວດ range ຕາມ initialized prefix ແລະ writable capacity ແຕ່ລະຕາມແຍກ; out-of-range ກັບ `BufError::SliceOutOfBound`, ຖ້າ end offset ເຂົ້າ `u32` ບໍ່ໄດ້ກັບ `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ດຶງຖື ຫຼື borrow ownership, ທັງ 2 ທີ່ຫຼັງຈະ break ອອກຈາກ view.
- `start` / `end` / `range`: absolute offset ໃນ bottom buffer.
- `flatten`: ຫົ່ວ view ລະດັບ merge ເປັນລະດັບດຽວ, offset ສະໜາມຕາມ outermost buffer.
- `IoBufExt::try_slice` / `slice`: slice ຕົ້ນ view ຂອງ read-only buffer ທຸກຕົ້ນ, `slice` ອອກ range ຈະ panic.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: slice ຕົ້ນ writable view ຂອງ writable buffer ທຸກຕົ້ນ.

`Slice` ສະເໜີ `IoBuf`, `IoBufMut` ແລະ `SetLen`: ເມື່ອ deconstruct, move bottom address ໄປ visible start, token ດຶງຖື allocation ທັງໂຕ, reconstruct ຕາມ token ເພື່ອ build ຕົ້ນ view ດຽວກັນ.

### Dual-segment vector

`IoPair<A, B>` ເປັນ pair ຂອງ 2 buffer, field ເປັນ public, ເອັດ submit 2 segments ໃນ 1 ການສຳພັດ.

- `new` / `into_inner`: wrap ແລະ ດຶງ 2 ownership ກັບ.
- `IoVecBuf`: `vec_len` ຄົງເປັນ 2, `total_len` ເປັນຂຶ້ນກັບ 2 initialized length, `into_raw_vec` ຂຽນໄດ້ສູງສຸດ 2 entry.
- `IoVecBufMut`: `total_cap` ເປັນຂຶ້ນກັບ 2 capacity, `into_raw_mut_vec` ຂຽນໄດ້ສູງສຸດ 2 writable entry, `set_vec_len` ວາດ segment ທຳອິດກ່ອນຈາກນັ້ນ allocate segment ທີ່ 2.

ເມື່ອ deconstruct buffer ທຳອິດ, guard ດຶງຖື token ກ່ອນ, ຖ້າ deconstruct ທີ່ 2 ອອກ panic, guard ຈະ restore ທຳອິດກັບ, ບໍ່ leak ແລະບໍ່ double free.

### Local ownership

`LocalBuf` ແລະ `LocalBufMut` ເປັນຂອງ 1 core ເທົ່ານັ້ນ, reference count ໃນ `Cell<u32>`, type ເປັນ neither `Send` ຫຼື `Sync`.

`LocalBuf` ມີວິທີເກັບ 3 ແບບ: payload ທີ່ບໍ່ເກີນ `INLINE_CAP` (23 ບາຍ) ເກັບໃນຄ່າ; payload ສະຖາບິດ ຊືມຈາກ `&'static [u8]`; payload ທີ່ໃຫຍ່ກວ່ານັ້ນ ໄວ້ໃນ block ສ່ວນປະກອບ. block ສ່ວນປະກອບມີ header 2 ແບບ: block ທຳມະດາ ໃຫ້ 16 ບາຍ `RcShared` ແລະ payload ໃນ allocation ດຽວກັນ, header ແຍກ `DetachedShared` ແຈ່ງໃຊ້ແຍກ ຕຶ້ນໄປຫາ raw block ຂະໜາດແຈ້ງແນ່. ມີແຕ່ `LocalBuf` ທີ່ implement `Clone`: payload ໂອນ ຊຳລຸມ byte ໄປ byte, payload ສະຖາບິດ ຊ່ຽງປະກອບ, block ສ່ວນປະກອບ ເພີ່ມ 1.

`LocalBuf` ເກີດ `Deref<Target = [u8]>` ແລະ `AsRef<[u8]>`, `LocalBufMut` ຕື່ມ `DerefMut` ແລະ `AsMut<[u8]>`.

- `INLINE_CAP`: ຂີດເທິງຂອງ payload ໂອນ, ຄ່າຕັ້ງ 23.
- `new` / `from_static`: empty value ບໍ່ allocate, static payload ບໍ່ copy.
- `copy_from_slice`：copy payload ເຂົ້າໃນ inline value ຫຼື normal shared block。
- `from_vec`：payload ທີ່ບໍ່ເກີນ `INLINE_CAP` ຈະ copy ເຂົ້າ inline；payload ທີ່ໃຫຍ່ກວ່ານັ້ນຈະ takeover heap allocation ຂອງ `Vec` ໂດຍກົງ，ບໍ່ copy ແລະ ບໍ່ reallocate；empty vector ຈະ process ຄື normal copy ແລ້ວ free ໂດຍຕົນເອງ。
- `len` / `is_empty` / `as_slice`: visible byte.
- `slice`: inline payload ຖືກ copy ເປັນ new inline value; static ແລະ shared block zero-copy share, shared block increment ກ່ອນ move pointer.
- `split_to` / `split_off`: ປິດ visible byte ເປັນ 2 ຕົ້ນໃນຕຳແໜ່ງກຳນົດ, shared block increment ref ແລະ move pointer, inline payload copy ນາທີ່.
- `try_into_mut`：ສຳເລັດພຽງເມື່ອ payload ເປັນ normal shared block ຫຼື detached header block ແລະ `ref_cnt == 1`；inline，static，ຍັງມີ owner ອື່ນ，ແລະ pooled block ຈະ return ເຊັ່ນເດີມ。Detached header block ຈະ detach header ກັບໄປພ້ອມ，ຕາມ original base address ແລະ capacity ກັບຄືນເປັນ headless writable buffer。ເມື່ອສຳເລັດ `len > 0` ຈາກ `ptr` ຈົນທ້າຍ block ຈະ writable，`len == 0` ຈະ reclaim prefix ໂດຍກົງ。

`IoBuf::into_raw` ຂອງ `LocalBuf` ດຶງ non-empty inline payload ຂຶ້ນ shared block ກ່ອນ, move token ບໍ່ເຮັດໃຫ້ address ທີ່ hand over ໃຫ້ kernel ແຕກ; empty inline ກັບ zero-length dangling address. Token `LocalRaw` ດຶງຖື original value ທັງໂຕ, `from_raw` ດຶງກັບໂດຍກົງ.

`LocalBufMut` ບໍ່ມີ inline path ແລະ ບໍ່ implement `Clone`：`with_cap` ເມື່ອ `cap > 0` ຈະ allocate raw headless block ຂະໜາດພໍດີ `cap` ໄບທ໌，ບໍ່ມີ header ໃດໆ，ດັ່ງນັ້ນ request 4 KiB ຈະ hit ຕົວ size class 4 KiB ຂອງ allocator ເລີຍ；`cap == 0` ຄືກັບ `new` ບໍ່ allocate。Exclusive drop ຈະ free raw block ໂດຍກົງ。

- `new` / `with_cap` / `with_shared_cap`: ສ້າງຄ່າປາຍ, ແຈ່ງໃຊ້ raw block ຂະໜາດແປ້ງ `cap` ບາຍ, ຫຼື ແຈ່ງໃຊ້ header ສ່ວນປະກອບກັບ payload ໃນການແຈ່ງຄັ້ງດຽວ ເພື່ອໃຫ້ `freeze` ທີ່ຕາມມາຮັບໄປໃຊ້ໄດ້ກົງໆ.
- `len` / `cap` / `is_empty` / `remaining_mut`: visible length, capacity, ກວດປົກກະຕິ ແລະ ສ່ວນ writable ທີ່ເຫຼືມ.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ອ່ານ-ຂຽນ visible byte ແລະ length adjustment, `set_len` ເປັນ `unsafe`.
- `clear`：hide byte ທັງໝົດ，ແລະ ເມື່ອເປັນ sole owner ຈະນຳ prefix ທີ່ຫວ່າງຢູ່ຕົ້ນ block ກັບຄືນເຂົ້າ capacity；detached header block ຈະ detach header ກັບໄປພ້ອມ，ກັບຄືນເປັນ headless state。
- `reserve`：ເມື່ອ remaining capacity ມີພຽງພໍບໍ່ allocate；ເປັນ sole owner ແລະ block ແດ່ໃຫຍ່ພຽງພໍ ຈະ move prefix ກັບໄປຕົ້ນ block ແລະ reclaim prefix；ຖ້າບໍ່ແລ້ວ allocate raw block ໃໝ່，capacity ເອີ້ນ max ຂອງ `len + additional`，`GROW_MIN`（64） ແລະ ຄົບເຄື່ອງຂອງ old capacity，ຫຼັງຈາກນັ້ນ copy prefix。
- `put_slice` / `put_u8`: ກ່ອນໜ້າ ໃຫ້ space ກ່ອນ append.
- `split_to_frozen` / `freeze`：freeze byte ທີ່ຕົ້ນ `at` ຫຼື ລາຍກຸ່ມທັງໝົດ ເປັນ read-only `LocalBuf`，share block ເດີ່ມກັບ mutable value ແລະ range ບໍ່ overlap；headless block ເມື່ອ share ຄັ້ງທຳອິດຈະ add detached header，`freeze` ຕໍ່ payload ທີ່ບໍ່ເກີນ `INLINE_CAP` ຈະ copy ເຂົ້າ inline ແລະ free raw block。

`LocalMutRaw` ເປັນ token ທີ່ hand over ໃຫ້ kernel; `LocalBufMut` ຂອງ `into_raw` ສົ່ງ visible prefix, `into_raw_mut` ສົ່ງ capacity ທັງໝົດ.

### Page size ແລະ alignment

`ALIGN_4K` (4096) ເປັນສະເພາະ minimum alignment ຂອງ direct I/O, ບໍ່ເທົ່າກັບ kernel base page: Apple Silicon base page ເປັນ 16 KiB, arm64 Linux ສ່ວນໜຶ່ງເປັນ 64 KiB. `PageArena` mapping length, `discard_range` reclaim span ແລະ backend `F_NOCACHE`/direct write offset ຕ້ອງຄິດໄລ່ຕາມ base page.

- `page_byte`: base page ຂອງ process ດຽວຂະນະ, ໃນ Unix ຖືກ resolve ດ້ວຍ `sysconf(_SC_PAGESIZE)`; ເມື່ອ `feature = "std"` ໃຊ້ `OnceLock` cache ຄັ້ງດຽວ, `no_std + alloc` build ຖາມທຸກຄັ້ງ, ບໍ່ໃຊ້ `OnceLock`; Windows, Miri ແລະ bare-metal ຍືດກັບຄືນໄປ `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O ແລະ descriptor-level non-cached transfer ນຳໃຊ້ granularity ດັ່ງກ່າວຢ່າງລະບຽບ.
- `page_round_up` / `page_round_down`: ບັບ length round up/down ເປັນ whole base page; ເມື່ອ round-up overflow ກໍ saturate ເປັນ `usize::MAX`, ເມື່ອຕ້ອງ allocate ກໍຍັງຖືກ layout check ແຕ້ງ.
- `PageArena`: `try_new` ບັບ capacity round up ເປັນ whole base page, `len` ມັ່ງເທົ່າກັບ base page ຄ້າວ; `discard_range` ຫົ່ງເຂົ້າມາສູ່ whole base page ເທົ່ານັ້ນ, cross-page range ບໍ່ສ່ວຍ sub-page data ທີ່ຍັງ alive.

### Page block pool

`SizeClass` ເປັນ 5 block size tiers, `CLASS_CNT` ເປັນ 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ເປັນ 1, 2, 4, 16 ແລະ 64 KB ຕາມລຳດັບ.
- `block_per_arena`: 3 tier ທຳອິດ 64 block ຕົ້ນ page block arena, `K16` ເປັນ 32 block, `K64` ເປັນ 16 block.
- `arena_byte_len`: block size ຄູນ block count, ສະເໜີເປັນຕົວປະກອບຂອງ 4KB.
- `for_size`: ຕົ້ນ tier ທີ່ນ້ອຍສູງສຸດທີ່ໃສ່ໄດ້, zero ຫຼື ເກີນ 64 KB ກັບ `None`.

`PoolCfg` ວັດແທກ reclaim strategy, `new` ດ້ວຍ default ບໍ່ keep page block arena, reclaim ຕໍ່ຕ້ອງໄປຫຼັງ 2 idle tick ຕໍ່ເນື່ອງ.

- `with_min_keep_arena` / `min_keep_arena`: ຕົ້ນ page block arena ທີ່ least ເມື່ອ idle ຕົ້ນ tier.
- `with_idle_tick_min` / `idle_tick_min`: ຈຳນວນ idle tick ຕໍ່ເນື່ອງ ກ່ອນໃຫ້ reclaim.

`BufPool` ໃນ single core ຈະຮັກສາ 5 tier ຂອງ page block region，page block region ແຕ່ລະ tier ຈະ map ໂດຍກົງຈາກ kernel，block state ຈະ compress ເຂົ້າ `u64` bitmap：available bit ຂອງ page block region 64 ຕົ້ນທຳອິດຈະ inline ຢູ່ໃນ bucket，ສ່ວນເພີ່ມຈະໄວ້ໃນ supplementary bitmap。Allocate ແລະ deallocate ເປັນ inline hot path；ເມື່ອ deallocate ໃຫ້ມີພຽງ page block region ທີ່ປ່ຽນຈາກ full ເປັນມີ free block ເທົ່ານັ້ນຈະ write available bit，ກໍລະນີອື່ນໆບໍ່ touch bitmap。Bucket state ຖືກໄວ້ໃນ `UnsafeCell`，operation ທຸກຄັ້ງຈະ take exclusive borrow ໃນດຽວກັນແລ້ວ end ນັ້ນ，ບໍ່ເກີດ borrow conflict ແລະ ບໍ່ pay runtime check ຂອງ `RefCell`；`handle_cnt` ຖືກໄວ້ໃນ first field ຂອງ struct，share first cache line ກັບ `Rc` count ແລະ hot field ຂອງ first bucket，deallocate path ຈະ read ກ່ອນ，ຕາມນັ້ນຈຶ່ງ decide ວ່າຈະ touch idle state ຫຼືບໍ່。

- `new` / `with_cfg` / `cfg`: ສ້າງ pool ແລະ ອ່ານ ຫຼື set strategy.
- `alloc` / `alloc_for`: ໃຫ້ ຕົ້ນ tier ທີ່ກຳນົດ ຫຼື ນ້ອຍສູງສຸດ, ທີ່ສອງ ຕົ້ນ zero ແລະ oversized ກັບ `None`.
- `trim_idle_rss`: ຮັບຄ່າອ່ານນາໂນວິນາທີແບບເອກະທົດ, ຄາດຄະເນລະດັບນ້ຳສູງສຸດດ້ວຍຄ່າສະເລ່ຍເຄື່ອນທີ່ແບບຖ່ວງນ້ຳໜັກເລກກຳລັງເຕົ້າຈຳນວນເຕັມ, ຍົກເລີກການແຜນທີ່ພື້ນທີ່ບລັອກໜ້າວ່າງ ຫຼື ຖິ້ມໜ້າທີ່ຄ້າງຢູ່ໃນທີ່, ພ້ອມທັງປ່ອຍຫົວຂໍ້ທີ່ແຊ່ແຂງໄວ້ໃນຄາຊ, ແລະ ສົ່ງຄືນຈຳນວນທີ່ເກັບຄືນໄດ້.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ຈຳນວນ block ທີ່ເຮັດວຽກ, arena ຂອງ block ທີ່ມາບ, ແລະ ຈຳນວນ byte ທີ່ມາບ ໃນລະດັບດຽວ ຫຼື ທັງໝົດ.
- Clone ເພາະແຕ່ increment handle count; ຕົ້ນ handle ທີ່ຫຼັງຖືກ reclaim, fully idle page block arena ຈະ unmap ທັນທີ, active page block arena ຈະ free ດ້ວຍຕົວເມື່ອ last block ກັບມາ.
- `PoolInner` ປະຕິບັດ `ReclaimHook`, `on_reclaim` ຂອງ `BufPool` ສົ່ງຕໍ່ໄປຫາ `trim_idle_rss`; ເກນການຕັດສິນຂອງ `has_reclaim` ສອດຄ່ອງກັບພື້ນທີ່ເກີນໃນສະພາບສະໝ່ຳສະເໝີຂອງ `trim_idle_rss`, ເຂດບລັກໜ້າເຈ້ຍທີ່ຖືກຮັກສາໄວ້ໃນສະພາບສະໝ່ຳສະເໝີ ແລະ ໄດ້ຖິ້ມໜ້າເຈ້ຍຄົງທີ່ໄປແລ້ວ ຈະບໍ່ຖືກນັບເປັນທີ່ກູ້ຄືນໄດ້, ລູບວຽນທີ່ຫວ່າງເປົ່າສາມາດນອນເຊາະໄດ້ຍາວນານ.
- `reclaim_weak`: ກັບຄືນ `Weak<dyn ReclaimHook>` ທີ່ bind ແລ້ວກັບ shared pool state. Hook ມັ່ງຢູ່ຕາມ page block arena, ເມື່ອ driver ນຳ register reclaim hook ບໍ່ຕ້ອງຮັກສາ `Rc<BufPool>` ທີ່ມີຢູ່ເພື່ອ `Weak` ເທົ່ານັ້ນ.

`PooledBuf` ເປັນ writable block ທີ່ borrow, drop, freeze ຫຼື token release ຈະ reclaim block ກັບ page block arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: visible length, block size, tier ແລະ length adjustment.
- `as_slice` / `as_mut_slice` / `set_len`: visible byte ແລະ `unsafe` length adjustment.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: ມຸມມອງທີ່ຍັງບໍ່ໄດ້ເລີ່ມຕົ້ນຂອງບລັອກທັງໝົດ ແລະ ທີ່ຢູ່ຂອງໄບຕ໌ທຳອິດ, ບໍ່ຂຶ້ນກັບການຕັດຄວາມຍາວດ້ວຍ `len`; ຜູ້ເອີ້ນທີ່ຮັກສາ headroom/tailroom ໄວ້ຍັງສາມາດເຂົ້າເຖິງຕຳແໜ່ງໃດໆໄດ້ໂດຍກົງເມື່ອ `len` ເປັນສູນ, ໂດຍບໍ່ຕ້ອງເກັບທີ່ຢູ່ພື້ນຖານໄວ້ເອງ. `as_uninit_mut` ເປັນວິທີການ `unsafe`, ຜູ້ເອີ້ນຕ້ອງຮັກສາສ່ວນຕົ້ນທີ່ເບິ່ງເຫັນໃຫ້ຢູ່ໃນສະຖານະເລີ່ມຕົ້ນແລ້ວ.
- `open_mut`：ຂະຫຍາຍຄວາມຍາວທີ່ເຫັນໄດ້ໄປເຖິງ `offset + need` ເມື່ອຕ້ອງການ ແລະ ກັບເສັ້ນສະໜາມທີ່ຂຽນໄດ້, ຂ້າມການຕັ້ງຄ່າສູນຊ້າງສຳລັບບລັອກທີ່ໄດ້ຈັດຕັ້ງຄ່າສົມບູນແລ້ວ; ເມື່ອໃດທີ່ເຄີຍຂຽນທາງມຸມເບິ່ງທີ່ບໍ່ໄດ້ຈັດຕັ້ງຄ່າ ຈົນເສຍໂປລິມີຂອງບລັອກສົມບູນ ກໍເຕີມສູນສ່ວນຫຼັງທີ່ຍັງບໍ່ໄດ້ຂຽນ ເມື່ອຕ້ອງການ.
- `freeze`: ແຊ່ແຂງໄບຕ໌ທີ່ເບິ່ງເຫັນໃຫ້ເປັນ `LocalBuf`, ປ່ຽນຫົວຂໍ້ເປັນຫົວຂໍ້ບລັອກທີ່ມີຟັງຊັນເອີ້ນກັບຄືນການປ່ອຍແບບກຳນົດເອງ; ຫົວຂໍ້ຖືກນຳອອກຈາກຄາຊພາຍໃນພຸລ, ເມື່ອມຸມມອງສຸດທ້າຍຖືກທຳລາຍຈະຖືກສົ່ງຄືນແລະເກັບໄວ້ໃນຄາຊ, ໃນສະພາບຄົງທີ່ທັງການແຊ່ແຂງແລະການປ່ອຍຕ່າງກໍບໍ່ມີການຈັດສັນ. ເຖິງແມ່ນວ່າຕົວຈັບພຸລຈະຖືກປ່ອຍທັງໝົດ, ບລັອກກໍຍັງຈະຖືກສົ່ງຄືນໄປຍັງພື້ນທີ່ບລັອກໜ້າທີ່ຖືກຕ້ອງ, ຄ່າຫວ່າງຈະຖືກສົ່ງຄືນໂດຍກົງ.
- Implement `IoBuf`, `IoBufMut` ແລະ `SetLen`; token `PooledRaw` ດຶງ block ທັງໂຕ.

### Combinator

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ແລະ `WriteAtRentExt` auto-implement ໃຫ້ corresponding stream ທັງໝົດ, ກັບ native `impl Future`, ບໍ່ boxing.

- `read_exact`：fill `0..buf_cap()`；first pass ຈະ hand ນຳ buffer ໃຫ້ stream ໂດຍກົງ，ບໍ່ wrap ດ້ວຍ `Slice`，fill ທ້າຍແລ້ວ return，ມີພຽງ partial read ຫຼື `Interrupted` ທີ່ຈະເຂົ້າ retry loop；capacity ເປັນ zero ຈະ success ໂດຍກົງ，ເກີນ `u32::MAX` ຈະ reject ກ່ອນ hand；source ເລີກ early ຈະ report `UnexpectedEof`，stream ຈູ່ buffer ໃຫ້ນ້ອຍລົງຈະ report `InvalidData`。
- `write_all`：write entire initialized prefix；first pass ຄືກັນ hand buffer ໂດຍກົງ，write ທ້າຍເດັດຖ້າ return；receiver ບໍ່ accept byte ແທັງໜຶ່ງຈະ report `WriteZero`。
- `write_vec_all`: ຂຽນ vector ທັງໝົດຕາມ `total_len`, ເມື່ອ partial write ກຽນແລ້ວ internal cursor ແກບ accepted bytes, ວົນຕໍ່ໄປຕັ້ງຂໍ້ຕໍ່ຈາກຕຳແໜ່ງທີ່ຖືກຕ້ອງ; ກັບຄືນ `(result, accepted bytes count, original vector)`, ເມື່ອ fail ກໍຍັງໃຫ້ written prefix, ຜູ້ເອີ້ງຕັດສິນຈາກນັ້ນວ່າສາມາດ replay ທັງໝົດໄດ້ບໍ່.
- `write_pair_all`: ຜ່ານ `IoPair` ສົ່ງບັບເຟີສອງສ່ວນໃນເທື່ອດຽວ; ຖ້າຊັ້ນການສົ່ງຂໍ້ມູນບໍ່ໄດ້ຮັບໄບຕ໌ເລີຍ ແລະ ປະຕິເສດການຂຽນແບບແຍກສ່ວນລວມກັນດ້ວຍ `Unsupported`, ຈະກັບຄືນໄປໃຊ້ `write_all` ສອງເທື່ອຕາມລຳດັບໂດຍອັດຕະໂນມັດ ແລະ ສົ່ງຄືນບັບເຟີທັງສອງກ້ອນເຊັ່ນເດີມ.
- `read_exact_at`: ດ້ວຍ `&self` ອ່ານ positioned ຕໍ່ເນື່ອງຈາກ `off`, offset ກ້າວຕາມ progress; offset ຜົນບວກເກີນ `u64` ກ່ອນ `BufError::OffsetOverflow`.
- `write_all_at`: ໃຊ້ `&self` ເພື່ອຊຸກຂຽນ prefix ທີ່ init ເດັດດຽນແລ້ວທັງໝົດ, ໃຫ້ສາມາດຂຽນ segment ທີ່ບໍ່ປະທົບກັນໄດ້ພ້ອມກັນໃນ handle ແດກັນ.

ເມື່ອ method ທຸກຂ້າງ error, buffer ສົ່ງກັບ error ແໜ່ງກັນ.

### Managed copy

`copy_managed` ແລະ `copy_managed_pooled` ຂຽນ window ທີ່ managed reader borrow ໄປ write end, window ທຳອິດ copy ເຂົ້າ staging, ຈາກນັ້ນ `consume` retire, ຈາກນັ້ນ submit write, ສະນັ້ນ write ບໍ່ borrow reader ຂອງ ring buffer.

- ຫາຕາເກືອນີ້ໃຊ້ loop ດຽວກັນ: ຈຶ່ງຕ້ອງ re-acquire ເມື່ອ staging capacity ບໍ່ພໍ window ດຽວຂະນະ, ບໍ່ແມ່ນກໍ reuse; window ລ້ວຍ raw copy ເຂົ້າ staging ແລ້ວ `set_len`, ຈາກນັ້ນ `consume` ເຊີງຢູ່.
- `copy_managed`: round ທຽມ allocate fixed 64 KB header-less `LocalBufMut` ເປັນ staging.
- `copy_managed_pooled`: ຮອບທຳອິດ ດຶງ ນ້ອຍສູງສຸດ ຕາມ window size ຈາກ pool, window ເພີ່ມຂຶ້ນເພີ່ມໄປ `K64` ສູງສຸດ, ເກີນ tier ທັງໝົດ ກ່ອນ `InvalidInput`; staging block ຈາກ pool, error ຫຼື cancel ຊ້ອນກັບໂດຍກົງ.
- ທັງ 2 ກັບ total accepted byte count ຂອງ write end, count ເກີນ `u64` ກ່ອນ `InvalidData`.

ແຕກຕ່າງກັນຂອງ 2 ເພາະແຕ່ staging source: ຕົ້ນທີ heap block ຕັ້ງເອງ, ຕົ້ນທີ 2 reuse pool block.

### Features ແລະ compilation gating

Default enable `std`; ເມື່ອ disable ແລ້ວ compile ດ້ວຍ `#![no_std]` + `alloc`, ສາມາດໃຊ້ໃນ no-OS target ເຊັ່ນ `aarch64-unknown-none`, `x86_64-unknown-none` ແລະອື່ນໆ.

- `default = ["std"]`: ຮັກສາ host behavior ນິ້ງສະເໜ່ມ.
- `std`: ເພີ່ມພຽງການແປງເປັນ `std::io::Error`, ພ້ອມທັງສົ່ງຕໍ່ `hio_trait/std` ແລະ `thiserror/std` ໂດຍກົງ.
- Unix `libc` dependency ຖືກ disable default features, ດັ່ງນັ້ນ `--no-default-features` `#![no_std]` build ໃຊ້ໄດ້.

ເມື່ອບໍ່ມີ `std`, `BufError` ຍັງ convert ເປັນ `hio_trait::IoError` ໄດ້, ສະເພາະ `std::io::Error` conversion ທຽມທີ່ຖືກ gate. Bare-metal target ແບ່ງ page block ໄປ global allocator `alloc_zeroed`, release ໄປ `dealloc`, `discard_chunk` ກັບຄືນ `false`.

### Error

`BufError` ມີ 3 variants: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ແລະ `OffsetOverflow { off, delta }`. ເມື່ອ enable `std` ກໍ convert ເປັນ `io::Error` ແລະ map ເຖິງ `InvalidInput`; ຕາເກືອ feature combination ແຕ່ລະຕາເກືອສາມາດ convert ເປັນ `hio_trait::IoError` ໄດ້.

## ລາຍລັອກການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
