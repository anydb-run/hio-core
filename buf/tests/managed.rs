//! Managed pool geometry: requested length bounds the exposed capacity, while
//! the adaptive class path still advertises a whole block.

use hio_buf::{BufPool, ManagedBuf, ManagedBufPool, SizeClass};
use hio_trait::{ErrorKind, IoBuf, IoBufMut, SetLen};

#[test]
fn try_new_rejects_invalid_geometry() {
  for (cap, len) in [
    (0, 1024),
    (8, 0),
    (8, SizeClass::K64.block_size() as u32 + 1),
  ] {
    let err = ManagedBufPool::try_new(BufPool::new(), cap, len)
      .err()
      .expect("invalid geometry must be rejected");
    assert_eq!(err.kind(), ErrorKind::InvalidInput, "cap={cap} len={len}");
  }
}

#[test]
fn acquire_hides_the_tail_above_buf_len() {
  let pool = ManagedBufPool::try_new(BufPool::new(), 8, 1500).unwrap();
  let mut buf = pool.acquire().unwrap();
  assert_eq!(
    buf.buf_cap(),
    1500,
    "a K2 block exposes only the requested length"
  );
  // SAFETY: the view is only measured, never written.
  assert_eq!(unsafe { buf.as_uninit() }.len(), 1500);
  assert_eq!(buf.class(), SizeClass::K2);

  // SAFETY: the loop initializes the whole advertised capacity and `set_len`
  // publishes it.
  for (idx, slot) in unsafe { buf.as_uninit() }.iter_mut().enumerate() {
    slot.write(idx as u8);
  }
  // SAFETY: the loop initialized the whole advertised capacity.
  unsafe { SetLen::set_len(&mut buf, 1500) };
  assert_eq!(buf.as_slice().len(), 1500);
  assert_eq!(buf.as_slice()[1499], 1499u32 as u8);

  let (raw, ptr, cap) = buf.into_raw_mut();
  assert_eq!(cap, 1500);
  assert!(!ptr.is_null());
  // SAFETY: `raw` came from the one decomposition above.
  let buf = unsafe { <ManagedBuf as IoBuf>::from_raw(raw) };
  assert_eq!(buf.len(), 1500);
}

#[test]
fn alloc_class_still_exposes_the_whole_block() {
  let pool = ManagedBufPool::try_new(BufPool::new(), 8, 1500).unwrap();
  let mut buf = pool.alloc_class(SizeClass::K4);
  assert_eq!(buf.buf_cap(), SizeClass::K4.block_size());
  // SAFETY: the view is only measured, never written.
  assert_eq!(unsafe { buf.as_uninit() }.len(), SizeClass::K4.block_size());
}

#[test]
fn acquire_stops_at_buf_cap_and_resumes_after_drop() {
  let pool = ManagedBufPool::try_new(BufPool::new(), 2, 1500).unwrap();
  let first = pool.acquire().unwrap();
  let second = pool.acquire().unwrap();
  assert_eq!(
    pool
      .acquire()
      .err()
      .expect("the third borrow exceeds buf_cap")
      .kind(),
    ErrorKind::WouldBlock,
  );
  drop(first);
  assert!(pool.acquire().is_ok(), "a returned block frees a slot");
  drop(second);
}

#[test]
fn raw_token_keeps_counting_against_buf_cap() {
  let pool = ManagedBufPool::try_new(BufPool::new(), 1, 1500).unwrap();
  let buf = pool.acquire().unwrap();
  let (raw, ptr, cap) = buf.into_raw_mut();
  assert_eq!(cap, 1500);
  assert!(!ptr.is_null());
  // The kernel still owns the block, so the budget stays full until the token
  // comes back.
  assert_eq!(
    pool
      .acquire()
      .err()
      .expect("the block is still owned")
      .kind(),
    ErrorKind::WouldBlock
  );
  // SAFETY: `raw` came from the one decomposition above.
  let buf = unsafe { <ManagedBuf as IoBuf>::from_raw(raw) };
  assert_eq!(buf.buf_cap(), 1500);
  drop(buf);
  assert!(pool.acquire().is_ok());
}

#[test]
fn raw_pointer_view_keeps_the_block_initialized() {
  let pool = BufPool::new();
  let class = SizeClass::K4;
  let pattern = 0xA5u8;
  {
    let mut block = pool.alloc(class);
    block.open_mut(0, 1)[0] = pattern;
  }
  // Taking the writable pointer must stay a pure address read: it must not
  // mark the block uninitialized, which would zero it on the next open.
  let managed = ManagedBufPool::try_new(pool.clone(), 8, class.block_size() as u32).unwrap();
  let mut buf = managed.alloc_class(class);
  assert!(!IoBufMut::buf_mut_ptr(&mut buf).is_null());
  drop(buf);
  drop(managed);
  assert_eq!(
    pool.alloc(class).open_mut(0, 1)[0],
    pattern,
    "buf_mut_ptr must not taint the pooled block"
  );
}
