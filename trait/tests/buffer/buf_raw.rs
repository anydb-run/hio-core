//! Raw decomposition round trips for the buffer contracts.
//!
//! Miri with Tree Borrows and strict provenance runs this file, so every round
//! trip must hand the kernel a pointer with write and free provenance instead
//! of a retagged `Unique`.

use std::{
  array::from_fn,
  cell::Cell,
  mem::{ManuallyDrop, MaybeUninit},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  panic::{AssertUnwindSafe, catch_unwind},
  ptr::{NonNull, copy_nonoverlapping, read, slice_from_raw_parts_mut},
  rc::Rc,
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_trait::{
  IoBuf, IoBufMut, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut, SetLen, UdpBatch, UdpBatchMut,
  UdpPktMeta, assert_size,
};

/// A 40-byte frame whose storage lives behind an owned raw pointer.
///
/// It mirrors `ikv_pool::OwnedFrame`: `type Raw = Self` keeps the whole handle
/// on the operation's stack frame instead of boxing the token, and the stored
/// `NonNull` keeps the data address stable across the move without any `Box`
/// reborrow that would disable the kernel's write permission.
struct OwnedFrame {
  ptr: NonNull<u8>,
  len: usize,
}

/// Payload size of one frame.
const FRAME_LEN: usize = 40;

impl OwnedFrame {
  fn new() -> Self {
    let boxed: Box<[u8; FRAME_LEN]> = Box::new([0; FRAME_LEN]);
    let head = Box::into_raw(boxed).cast::<u8>();
    // SAFETY: a boxed allocation is never null.
    let ptr = unsafe { NonNull::new_unchecked(head) };
    Self {
      ptr,
      len: FRAME_LEN,
    }
  }
}

impl Drop for OwnedFrame {
  fn drop(&mut self) {
    let wide = slice_from_raw_parts_mut(self.ptr.as_ptr(), FRAME_LEN);
    // SAFETY: the pointer came from `Box::into_raw` with the same layout and is
    // freed exactly once, when the last handle drops.
    drop(unsafe { Box::from_raw(wide) });
  }
}

// SAFETY: `into_raw` hands back the same handle as its token, and the stored
// raw pointer names the heap allocation that handle owns, so the address stays
// stable across the move.
unsafe impl IoBuf for OwnedFrame {
  type Raw = Self;

  fn as_init(&self) -> &[u8] {
    // SAFETY: the frame owns `FRAME_LEN` initialized bytes and `len` stays
    // within that bound.
    unsafe { from_raw_parts(self.ptr.as_ptr(), self.len) }
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let len = self.len;
    let head = self.ptr.as_ptr().cast_const();
    (self, head, len)
  }

  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw
  }
}

// SAFETY: the length is checked against the fixed frame size, and the frame is
// zero filled when allocated.
unsafe impl SetLen for OwnedFrame {
  unsafe fn set_len(&mut self, len: usize) {
    assert!(len <= FRAME_LEN, "length exceeds the frame");
    self.len = len;
  }
}

// SAFETY: `into_raw_mut` keeps the same handle in `Raw` and exposes the whole
// zero-filled allocation for writes.
unsafe impl IoBufMut for OwnedFrame {
  /// # Safety
  /// The visible prefix must stay initialized until the next `set_len` or
  /// `into_raw_mut`.
  unsafe fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let head = self.ptr.as_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the frame owns `FRAME_LEN` writable bytes.
    unsafe { from_raw_parts_mut(head, FRAME_LEN) }
  }

  fn buf_cap(&self) -> usize {
    FRAME_LEN
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let head = self.ptr.as_ptr();
    (self, head, FRAME_LEN)
  }
}

/// Byte size of one tracked element payload.
const TRACK_LEN: usize = 8;

/// Tracked element whose token shares its layout.
///
/// `TrackRaw` names the same fields as `TrackBuf`, so `size_of` and `align_of`
/// match and a container can rewrite its element buffer in place.
struct TrackBuf {
  ptr: NonNull<u8>,
  len: usize,
  made: Rc<Cell<usize>>,
  gone: Rc<Cell<usize>>,
  budget: Rc<Cell<usize>>,
}

/// Owner token of [`TrackBuf`], a different type with the same layout.
struct TrackRaw {
  ptr: NonNull<u8>,
  len: usize,
  made: Rc<Cell<usize>>,
  gone: Rc<Cell<usize>>,
  budget: Rc<Cell<usize>>,
}

impl TrackBuf {
  fn new(made: &Rc<Cell<usize>>, gone: &Rc<Cell<usize>>, budget: &Rc<Cell<usize>>) -> Self {
    let boxed: Box<[u8; TRACK_LEN]> = Box::new([0; TRACK_LEN]);
    let head = Box::into_raw(boxed).cast::<u8>();
    // SAFETY: a boxed allocation is never null.
    let ptr = unsafe { NonNull::new_unchecked(head) };
    made.set(made.get() + 1);
    Self {
      ptr,
      len: TRACK_LEN,
      made: Rc::clone(made),
      gone: Rc::clone(gone),
      budget: Rc::clone(budget),
    }
  }

  /// Consumes one split permit, reporting whether the budget allowed it.
  fn permit(&self) -> bool {
    let left = self.budget.get();
    if left == 0 {
      return false;
    }
    self.budget.set(left - 1);
    true
  }

  /// Moves the handle and counters into a token without freeing the payload.
  fn into_token(self) -> (TrackRaw, *mut u8, usize) {
    let me = ManuallyDrop::new(self);
    let head = me.ptr.as_ptr();
    let len = me.len;
    let raw = TrackRaw {
      ptr: me.ptr,
      len,
      // SAFETY: `me` is never dropped, so reading each reference counted field
      // out of it transfers ownership exactly once and leaks no count.
      made: unsafe { read(&raw const me.made) },
      // SAFETY: same transfer as above.
      gone: unsafe { read(&raw const me.gone) },
      // SAFETY: same transfer as above.
      budget: unsafe { read(&raw const me.budget) },
    };
    (raw, head, len)
  }
}

impl Drop for TrackBuf {
  fn drop(&mut self) {
    let wide = slice_from_raw_parts_mut(self.ptr.as_ptr(), TRACK_LEN);
    // SAFETY: the pointer came from `Box::into_raw` with the same layout and is
    // freed exactly once, when the last handle drops.
    drop(unsafe { Box::from_raw(wide) });
    self.gone.set(self.gone.get() + 1);
  }
}

// SAFETY: `into_raw` moves the allocation handle into `TrackRaw`, and
// `from_raw` rebuilds the element from exactly that token.
unsafe impl IoBuf for TrackBuf {
  type Raw = TrackRaw;

  fn as_init(&self) -> &[u8] {
    // SAFETY: the element owns `TRACK_LEN` initialized bytes and `len` stays
    // within that bound.
    unsafe { from_raw_parts(self.ptr.as_ptr(), self.len) }
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    assert!(self.permit(), "split budget exhausted");
    // The element still owns its allocation; `TrackRaw` takes it over.
    let (raw, head, len) = self.into_token();
    (raw, head.cast_const(), len)
  }

  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let TrackRaw {
      ptr,
      len,
      made,
      gone,
      budget,
    } = raw;
    Self {
      ptr,
      len,
      made,
      gone,
      budget,
    }
  }
}

// SAFETY: the length is checked against the fixed payload size, and the payload
// is zero filled when allocated.
unsafe impl SetLen for TrackBuf {
  unsafe fn set_len(&mut self, len: usize) {
    assert!(len <= TRACK_LEN, "length exceeds the payload");
    self.len = len;
  }
}

// SAFETY: `into_raw_mut` moves the allocation handle into `TrackRaw` and offers
// the whole payload for writes.
unsafe impl IoBufMut for TrackBuf {
  /// # Safety
  /// The visible prefix must stay initialized until the next `set_len` or
  /// `into_raw_mut`.
  unsafe fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let head = self.ptr.as_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the element owns `TRACK_LEN` writable bytes.
    unsafe { from_raw_parts_mut(head, TRACK_LEN) }
  }

  fn buf_cap(&self) -> usize {
    TRACK_LEN
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    assert!(self.permit(), "split budget exhausted");
    let (raw, head, _) = self.into_token();
    (raw, head, TRACK_LEN)
  }
}

/// Byte capacity of one wide element payload.
const WIDE_CAP: usize = 16;

/// Tracked element whose token is narrower than the element.
///
/// `size_of::<WideBuf>()` (48) differs from `size_of::<WideRaw>()` (40), so a
/// container has to build a fresh token table instead of rewriting in place.
struct WideBuf {
  ptr: NonNull<u8>,
  len: usize,
  cap: usize,
  made: Rc<Cell<usize>>,
  gone: Rc<Cell<usize>>,
  budget: Rc<Cell<usize>>,
}

/// Owner token of [`WideBuf`]; every wide buffer has the same capacity.
struct WideRaw {
  ptr: NonNull<u8>,
  len: usize,
  made: Rc<Cell<usize>>,
  gone: Rc<Cell<usize>>,
  budget: Rc<Cell<usize>>,
}

impl WideBuf {
  fn new(
    len: usize,
    made: &Rc<Cell<usize>>,
    gone: &Rc<Cell<usize>>,
    budget: &Rc<Cell<usize>>,
  ) -> Self {
    let boxed: Box<[u8; WIDE_CAP]> = Box::new([0; WIDE_CAP]);
    let head = Box::into_raw(boxed).cast::<u8>();
    // SAFETY: a boxed allocation is never null.
    let ptr = unsafe { NonNull::new_unchecked(head) };
    made.set(made.get() + 1);
    Self {
      ptr,
      len,
      cap: WIDE_CAP,
      made: Rc::clone(made),
      gone: Rc::clone(gone),
      budget: Rc::clone(budget),
    }
  }

  /// Consumes one split permit, reporting whether the budget allowed it.
  fn permit(&self) -> bool {
    let left = self.budget.get();
    if left == 0 {
      return false;
    }
    self.budget.set(left - 1);
    true
  }

  /// Moves the handle and counters into a token without freeing the payload.
  fn into_token(self) -> (WideRaw, *mut u8, usize, usize) {
    let me = ManuallyDrop::new(self);
    let head = me.ptr.as_ptr();
    let len = me.len;
    let cap = me.cap;
    let raw = WideRaw {
      ptr: me.ptr,
      len,
      // SAFETY: `me` is never dropped, so reading each reference counted field
      // out of it transfers ownership exactly once and leaks no count.
      made: unsafe { read(&raw const me.made) },
      // SAFETY: same transfer as above.
      gone: unsafe { read(&raw const me.gone) },
      // SAFETY: same transfer as above.
      budget: unsafe { read(&raw const me.budget) },
    };
    (raw, head, len, cap)
  }
}

impl Drop for WideBuf {
  fn drop(&mut self) {
    let wide = slice_from_raw_parts_mut(self.ptr.as_ptr(), WIDE_CAP);
    // SAFETY: the pointer came from `Box::into_raw` with the same layout and is
    // freed exactly once, when the last handle drops.
    drop(unsafe { Box::from_raw(wide) });
    self.gone.set(self.gone.get() + 1);
  }
}

// SAFETY: `into_raw` moves the allocation handle into `WideRaw`, and `from_raw`
// rebuilds the element from exactly that token.
unsafe impl IoBuf for WideBuf {
  type Raw = WideRaw;

  fn as_init(&self) -> &[u8] {
    // SAFETY: the element owns `WIDE_CAP` initialized bytes and `len` stays
    // within that bound.
    unsafe { from_raw_parts(self.ptr.as_ptr(), self.len) }
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    assert!(self.permit(), "split budget exhausted");
    let (raw, head, len, _) = self.into_token();
    (raw, head.cast_const(), len)
  }

  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let WideRaw {
      ptr,
      len,
      made,
      gone,
      budget,
    } = raw;
    Self {
      ptr,
      len,
      cap: WIDE_CAP,
      made,
      gone,
      budget,
    }
  }
}

// SAFETY: the length is checked against the fixed capacity, and the payload is
// zero filled when allocated.
unsafe impl SetLen for WideBuf {
  unsafe fn set_len(&mut self, len: usize) {
    assert!(len <= self.cap, "length exceeds the payload");
    self.len = len;
  }
}

// SAFETY: `into_raw_mut` moves the allocation handle into `WideRaw` and offers
// the whole capacity for writes.
unsafe impl IoBufMut for WideBuf {
  /// # Safety
  /// The visible prefix must stay initialized until the next `set_len` or
  /// `into_raw_mut`.
  unsafe fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let head = self.ptr.as_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the element owns `WIDE_CAP` writable bytes.
    unsafe { from_raw_parts_mut(head, self.cap) }
  }

  fn buf_cap(&self) -> usize {
    self.cap
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    assert!(self.permit(), "split budget exhausted");
    let (raw, head, _, cap) = self.into_token();
    (raw, head, cap)
  }
}

/// One created or destroyed element counter.
type Counter = Rc<Cell<usize>>;

/// Fresh created and destroyed counters.
fn count_new() -> (Counter, Counter) {
  (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)))
}

/// Asserts that every created tracked element was destroyed.
fn assert_balanced(made: &Rc<Cell<usize>>, gone: &Rc<Cell<usize>>, n: usize) {
  assert_eq!(made.get(), n);
  assert_eq!(gone.get(), n);
}

/// Decomposes a read container and reports whether the split panicked.
fn into_raw_panic<C: IoVecBuf>(container: C) -> bool {
  let mut dst_li = [IoSliceRaw::EMPTY; 3];
  catch_unwind(AssertUnwindSafe(|| {
    let _ = container.into_raw_vec(&mut dst_li);
  }))
  .is_err()
}

/// Decomposes a write container and reports whether the split panicked.
fn into_raw_mut_panic<C: IoVecBufMut>(container: C) -> bool {
  let mut dst_li = [IoSliceMutRaw::EMPTY; 3];
  catch_unwind(AssertUnwindSafe(|| {
    let _ = container.into_raw_mut_vec(&mut dst_li);
  }))
  .is_err()
}

#[test]
fn vec_round_trip() {
  let data = b"hello raw".to_vec();
  let (raw, head, len) = data.into_raw();
  assert_eq!(len, 9);
  // SAFETY: `head` is valid for `len` readable bytes owned by `raw`.
  assert_eq!(unsafe { from_raw_parts(head, len) }, b"hello raw");
  // SAFETY: `raw` came from the matching `into_raw` call.
  let data = unsafe { Vec::<u8>::from_raw(raw) };
  assert_eq!(data, b"hello raw");
}

#[test]
fn vec_empty_round_trip() {
  let empty: Vec<u8> = Vec::new();
  let (raw, head, len) = empty.into_raw();
  assert_eq!(len, 0);
  // An empty vector keeps a dangling but non-null pointer.
  assert!(!head.is_null());
  // SAFETY: `raw` came from the matching `into_raw` call.
  let back = unsafe { Vec::<u8>::from_raw(raw) };
  assert!(back.is_empty());
}

#[test]
fn vec_mut_write_round_trip() {
  let mut buf = Vec::with_capacity(16);
  buf.extend_from_slice(b"abc");
  let cap = buf.capacity();
  let (raw, head, len) = buf.into_raw_mut();
  // A write buffer is offered its whole capacity, not only the initialized
  // prefix.
  assert_eq!(len, cap);
  assert!(cap >= 6);
  // SAFETY: `head` covers the whole capacity of the live allocation held by
  // `raw`, and the six bytes written stay within it.
  unsafe { copy_nonoverlapping(b"abcdef".as_ptr(), head, 6) };
  // SAFETY: `raw` came from the matching `into_raw_mut` call.
  let mut buf = unsafe { Vec::<u8>::from_raw(raw) };
  // SAFETY: bytes `3..6` were initialized above and fit the capacity.
  unsafe { buf.set_len(6) };
  assert_eq!(buf.as_slice(), b"abcdef");
}

#[test]
fn buf_view_match() {
  let mut buf = Vec::with_capacity(8);
  buf.extend_from_slice(b"ab");
  assert_eq!(buf.buf_len(), 2);
  assert_eq!(buf.buf_ptr(), buf.as_ptr());
  assert_eq!(buf.buf_mut_ptr(), buf.as_mut_ptr());
  assert_eq!(buf.buf_cap(), buf.capacity());
  // SAFETY: the view is only measured, never written.
  assert_eq!(unsafe { buf.as_uninit() }.len(), buf.capacity());
  assert!(!buf.is_empty());
  assert!(Vec::<u8>::new().is_empty());
}

#[test]
fn box_slice_round_trip() {
  let data: Box<[u8]> = b"boxed".to_vec().into_boxed_slice();
  let (raw, head, len) = data.into_raw();
  assert_eq!(len, 5);
  // SAFETY: `head` is valid for `len` readable bytes owned by `raw`.
  assert_eq!(unsafe { from_raw_parts(head, len) }, b"boxed");
  // SAFETY: `raw` came from the matching `into_raw` call.
  let data = unsafe { <Box<[u8]> as IoBuf>::from_raw(raw) };
  assert_eq!(&*data, b"boxed");
}

#[test]
fn box_slice_set_len_keeps_full_slice() {
  let mut data: Box<[u8]> = b"boxed".to_vec().into_boxed_slice();
  // SAFETY: `3 <= 5`, and the boxed slice is fully initialized.
  unsafe { data.set_len(3) };
  assert_eq!(data.buf_len(), 5);
  assert_eq!(data.buf_cap(), 5);
}

#[test]
fn box_array_zero_round_trip() {
  let zero: Box<[u8; 0]> = Box::new([]);
  let (raw, head, len) = zero.into_raw();
  assert_eq!(len, 0);
  assert!(!head.is_null());
  // SAFETY: `raw` came from the matching `into_raw` call.
  let zero = unsafe { <Box<[u8; 0]> as IoBuf>::from_raw(raw) };
  assert!(zero.as_slice().is_empty());
}

#[test]
fn box_array_round_trip() {
  let data: Box<[u8; 32]> = Box::new([0; 32]);
  let (raw, head, len) = data.into_raw_mut();
  assert_eq!(len, 32);
  // SAFETY: `head` covers all 32 writable bytes of the live allocation.
  unsafe { head.write_bytes(0x5a, 32) };
  // SAFETY: `raw` came from the matching `into_raw_mut` call.
  let mut data = unsafe { <Box<[u8; 32]> as IoBuf>::from_raw(raw) };
  // SAFETY: the whole array is within the capacity and was just written.
  unsafe { data.set_len(32) };
  assert_eq!(data.as_init(), [0x5a; 32]);
}

#[test]
fn string_round_trip() {
  let text = String::from("utf8 text");
  let expected = text.len();
  let (raw, head, len) = text.into_raw();
  assert_eq!(len, expected);
  // SAFETY: `head` is valid for `len` readable bytes owned by `raw`.
  assert_eq!(unsafe { from_raw_parts(head, len) }, b"utf8 text");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { String::from_raw(raw) };
  assert_eq!(text, "utf8 text");
}

#[test]
fn static_slice_round_trip() {
  const BYTE: &[u8] = b"static bytes";
  let (raw, head, len) = BYTE.into_raw();
  assert_eq!(len, BYTE.len());
  // SAFETY: a `'static` slice stays valid for the whole program.
  assert_eq!(unsafe { from_raw_parts(head, len) }, BYTE);
  // SAFETY: `raw` is the same borrow that was decomposed.
  let back = unsafe { <&'static [u8]>::from_raw(raw) };
  assert_eq!(back, BYTE);
}

#[test]
fn static_str_round_trip() {
  const TEXT: &str = "static text";
  let expected = TEXT.as_bytes();
  let (raw, head, len) = TEXT.into_raw();
  assert_eq!(len, expected.len());
  // SAFETY: a `'static` string stays valid for the whole program.
  assert_eq!(unsafe { from_raw_parts(head, len) }, expected);
  // SAFETY: `raw` is the same borrow that was decomposed.
  let back = unsafe { <&'static str>::from_raw(raw) };
  assert_eq!(back, TEXT);
}

#[test]
fn empty_boundary_round_trip() {
  let text = String::new();
  let (raw, head, len) = text.into_raw();
  assert_eq!(len, 0);
  // An empty string keeps a dangling but non-null pointer.
  assert!(!head.is_null());
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { String::from_raw(raw) };
  assert!(text.is_empty());

  const EMPTY_BYTE: &[u8] = b"";
  let (raw, head, len) = EMPTY_BYTE.into_raw();
  assert_eq!(len, 0);
  // An empty slice still exposes a dangling but readable address.
  assert!(!head.is_null());
  // SAFETY: `raw` is the same borrow that was decomposed.
  let back = unsafe { <&'static [u8]>::from_raw(raw) };
  assert!(back.is_empty());

  const EMPTY_TEXT: &str = "";
  let (raw, _head, len) = EMPTY_TEXT.into_raw();
  assert_eq!(len, 0);
  // SAFETY: `raw` is the same borrow that was decomposed.
  let back = unsafe { <&'static str>::from_raw(raw) };
  assert!(back.is_empty());
}

#[test]
fn owned_frame_round_trip() {
  let frame = OwnedFrame::new();
  let (raw, head, len) = frame.into_raw_mut();
  assert_eq!(len, FRAME_LEN);
  // SAFETY: `head` covers the whole frame allocation owned by `raw`.
  unsafe { copy_nonoverlapping(b"frame".as_ptr(), head, 5) };
  // SAFETY: `raw` is the handle that `into_raw_mut` returned.
  let mut frame = unsafe { OwnedFrame::from_raw(raw) };
  // SAFETY: the first five bytes were initialized above and fit the frame.
  unsafe { frame.set_len(5) };
  assert_eq!(frame.as_init(), b"frame");
  // SAFETY: `3 <= FRAME_LEN`, and the bytes below it are initialized.
  unsafe { frame.set_len(3) };
  assert_eq!(frame.as_init(), b"fra");
}

#[test]
fn array_vec_decompose() {
  let buf_li = [b"one".to_vec(), b"two!".to_vec(), Vec::new()];
  assert_eq!(IoVecBuf::vec_len(&buf_li), 3);
  assert_eq!(buf_li.total_len(), 7);
  let mut dst_li = [IoSliceRaw::EMPTY; 3];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 3);
  assert_eq!(dst_li[0].len, 3);
  assert_eq!(dst_li[1].len, 4);
  assert_eq!(dst_li[2].len, 0);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"one");
  // SAFETY: the second entry stays valid for the same reason.
  let second = unsafe { from_raw_parts(dst_li[1].ptr, dst_li[1].len) };
  assert_eq!(second, b"two!");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <[Vec<u8>; 3] as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[0], b"one");
  assert_eq!(buf_li[1], b"two!");
  assert!(buf_li[2].is_empty());
}

#[test]
fn array_vec_truncated_dst() {
  let buf_li = [b"a".to_vec(), b"bb".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  // Only one entry fits, but the whole vector is still decomposed.
  assert_eq!(wrote, 1);
  assert_eq!(dst_li[0].len, 1);
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[1], b"bb");
}

#[test]
fn vec_vec_decompose() {
  let buf_li = vec![b"alpha".to_vec(), b"beta".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: the entry stays valid while `raw` owns the element allocations.
  let second = unsafe { from_raw_parts(dst_li[1].ptr, dst_li[1].len) };
  assert_eq!(second, b"beta");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <Vec<Vec<u8>> as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[0], b"alpha");
  assert_eq!(buf_li[1], b"beta");
}

#[test]
fn vec_vec_empty_dst() {
  let buf_li = vec![b"x".to_vec()];
  let (raw, wrote) = buf_li.into_raw_vec(&mut []);
  assert_eq!(wrote, 0);
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <Vec<Vec<u8>> as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[0], b"x");
}

#[test]
fn box_slice_of_box_decompose() {
  let buf_li: Box<[Box<[u8]>]> = vec![
    b"box0".to_vec().into_boxed_slice(),
    b"box1!".to_vec().into_boxed_slice(),
  ]
  .into_boxed_slice();
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"box0");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <Box<[Box<[u8]>]> as IoVecBuf>::from_raw(raw) };
  assert_eq!(&*buf_li[0], b"box0");
  assert_eq!(&*buf_li[1], b"box1!");
}

#[test]
fn array_vec_mut_decompose() {
  let buf_li = [
    Vec::with_capacity(4),
    Vec::with_capacity(4),
    Vec::with_capacity(2),
  ];
  let cap_li = [
    buf_li[0].capacity(),
    buf_li[1].capacity(),
    buf_li[2].capacity(),
  ];
  assert_eq!(IoVecBufMut::vec_len(&buf_li), 3);
  assert_eq!(buf_li.total_cap(), cap_li.iter().sum());
  let mut dst_li = [IoSliceMutRaw::EMPTY; 3];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 3);
  assert_eq!(dst_li[0].len, cap_li[0]);
  assert_eq!(dst_li[1].len, cap_li[1]);
  assert_eq!(dst_li[2].len, cap_li[2]);
  // SAFETY: every entry covers the capacity of its live element allocation.
  unsafe {
    copy_nonoverlapping(b"abcd".as_ptr(), dst_li[0].ptr, 4);
    copy_nonoverlapping(b"efg".as_ptr(), dst_li[1].ptr, 3);
  }
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <[Vec<u8>; 3] as IoVecBufMut>::from_raw(raw) };
  // SAFETY: the first seven bytes of the vector were initialized above.
  unsafe { buf_li.set_vec_len(7) };
  assert_eq!(buf_li[0].as_slice(), b"abcd");
  assert_eq!(buf_li[1].as_slice(), b"efg");
  assert!(buf_li[2].is_empty());
  assert_eq!(buf_li.iter().map(Vec::len).sum::<usize>(), 7);
}

#[test]
fn vec_vec_mut_decompose() {
  let buf_li = vec![Vec::with_capacity(2), Vec::with_capacity(3)];
  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: both entries cover the capacity of their live allocations.
  unsafe {
    copy_nonoverlapping(b"hi".as_ptr(), dst_li[0].ptr, 2);
    copy_nonoverlapping(b"the".as_ptr(), dst_li[1].ptr, 3);
  }
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Vec<Vec<u8>> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: the five initialized bytes fit the summed capacity of five.
  unsafe { buf_li.set_vec_len(5) };
  assert_eq!(buf_li[0].as_slice(), b"hi");
  assert_eq!(buf_li[1].as_slice(), b"the");
}

#[test]
fn vec_vec_mut_empty_dst() {
  let buf_li = vec![Vec::<u8>::with_capacity(2)];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut []);
  assert_eq!(wrote, 0);
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Vec<Vec<u8>> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: a zero length always fits the summed capacity.
  unsafe { buf_li.set_vec_len(0) };
  assert_eq!(IoVecBufMut::vec_len(&buf_li), 1);
}

#[test]
fn box_slice_of_box_mut_decompose() {
  let buf_li: Box<[Box<[u8]>]> = Vec::new().into_boxed_slice();
  let mut dst_li = [IoSliceMutRaw::EMPTY];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  // An empty box has no element, so no entry is written.
  assert_eq!(wrote, 0);
  assert_eq!(dst_li[0].len, 0);
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Box<[Box<[u8]>]> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: a zero length is always inside the summed capacity.
  unsafe { buf_li.set_vec_len(0) };
  assert!(buf_li.is_empty());
}

#[test]
fn box_slice_of_box_mut_decompose_full() {
  let buf_li: Box<[Box<[u8]>]> = vec![
    b"aa".to_vec().into_boxed_slice(),
    b"bb".to_vec().into_boxed_slice(),
  ]
  .into_boxed_slice();
  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: both entries cover the full extent of their live box.
  unsafe { copy_nonoverlapping(b"c".as_ptr(), dst_li[0].ptr, 1) };
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Box<[Box<[u8]>]> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: the payload bytes were initialized above and fit both slices.
  unsafe { buf_li.set_vec_len(3) };
  // A boxed slice cannot hide its tail, so both slices stay fully visible even
  // though only three bytes were offered.
  assert_eq!(&*buf_li[0], b"ca");
  assert_eq!(&*buf_li[1], b"bb");
}

#[test]
fn set_vec_len_shrinks() {
  let buf_li = [Vec::from(b"abcd"), Vec::from(b"efgh")];
  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <[Vec<u8>; 2] as IoVecBufMut>::from_raw(raw) };
  assert_eq!(buf_li.iter().map(Vec::len).sum::<usize>(), 8);
  // SAFETY: the first byte is initialized, and every later element is emptied.
  unsafe { buf_li.set_vec_len(1) };
  assert_eq!(buf_li[0].as_slice(), b"a");
  assert!(buf_li[1].is_empty());
  assert_eq!(buf_li.iter().map(Vec::len).sum::<usize>(), 1);
}

#[test]
fn box_slice_mut_write() {
  let mut data: Box<[u8]> = b"seed".to_vec().into_boxed_slice();
  assert_eq!(data.buf_cap(), 4);
  // SAFETY: the view is only measured, never written.
  assert_eq!(unsafe { data.as_uninit() }.len(), 4);
  let head = data.buf_mut_ptr();
  // SAFETY: `head` covers the four writable bytes of the live box.
  unsafe { copy_nonoverlapping(b"read".as_ptr(), head, 4) };
  assert_eq!(data.as_init(), b"read");
  let (raw, head, len) = data.into_raw_mut();
  assert_eq!(len, 4);
  // SAFETY: `head` still covers the four bytes owned by `raw`.
  unsafe { copy_nonoverlapping(b"done".as_ptr(), head, 4) };
  // SAFETY: `raw` came from the matching `into_raw_mut` call.
  let mut data = unsafe { <Box<[u8]> as IoBuf>::from_raw(raw) };
  // SAFETY: the whole boxed slice is initialized and `4` fits it.
  unsafe { data.set_len(4) };
  assert_eq!(data.as_init(), b"done");
}

#[test]
fn vec_vec_mut_truncated_dst() {
  let buf_li = vec![Vec::<u8>::with_capacity(2), Vec::with_capacity(2)];
  let mut dst_li = [IoSliceMutRaw::EMPTY];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 1);
  assert_eq!(dst_li[0].len, 2);
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Vec<Vec<u8>> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: a zero length fits the summed capacity.
  unsafe { buf_li.set_vec_len(0) };
  assert_eq!(IoVecBufMut::vec_len(&buf_li), 2);
  assert!(buf_li.iter().all(Vec::is_empty));
}

#[test]
fn dst_longer_than_vec() {
  let buf_li = [b"xy".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 3];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 1);
  assert_eq!(dst_li[0].len, 2);
  // Entries past the vector stay untouched.
  assert!(dst_li[1].ptr.is_null());
  assert_eq!(dst_li[1].len, 0);
  assert!(dst_li[2].ptr.is_null());
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <[Vec<u8>; 1] as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[0], b"xy");
}

#[test]
fn wide_vec_decompose() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(usize::MAX));
  let buf_li = vec![
    WideBuf::new(4, &made, &gone, &budget),
    WideBuf::new(2, &made, &gone, &budget),
  ];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  assert_eq!(dst_li[0].len, 4);
  assert_eq!(dst_li[1].len, 2);
  // SAFETY: every entry covers the live payload of its element.
  assert_eq!(unsafe { from_raw_parts(dst_li[0].ptr, 4) }, [0; 4]);
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <Vec<WideBuf> as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li[1].buf_len(), 2);
  assert_eq!(made.get(), 2);
  assert_eq!(gone.get(), 0);
  drop(buf_li);
  assert_balanced(&made, &gone, 2);
}

#[test]
fn wide_vec_mut_decompose() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(usize::MAX));
  let buf_li = vec![
    WideBuf::new(0, &made, &gone, &budget),
    WideBuf::new(0, &made, &gone, &budget),
  ];
  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry covers the capacity of its live element.
  unsafe { copy_nonoverlapping(b"abcd".as_ptr(), dst_li[0].ptr, 4) };
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let mut buf_li = unsafe { <Vec<WideBuf> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: the four bytes written above fit the summed capacity.
  unsafe { buf_li.set_vec_len(4) };
  assert_eq!(buf_li[0].as_init(), b"abcd");
  assert_eq!(buf_li[1].buf_len(), 0);
  drop(buf_li);
  assert_balanced(&made, &gone, 2);
}

#[test]
fn wide_box_decompose() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(usize::MAX));
  let buf_li: Box<[WideBuf]> = (0..2)
    .map(|_| WideBuf::new(1, &made, &gone, &budget))
    .collect();
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let buf_li = unsafe { <Box<[WideBuf]> as IoVecBuf>::from_raw(raw) };
  assert_eq!(buf_li.len(), 2);
  drop(buf_li);
  assert_balanced(&made, &gone, 2);
}

#[test]
fn wide_array_mut_decompose() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(usize::MAX));
  let buf_li: [WideBuf; 2] = from_fn(|_| WideBuf::new(0, &made, &gone, &budget));
  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_mut_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: `raw` came from the matching `into_raw_mut_vec` call.
  let buf_li = unsafe { <[WideBuf; 2] as IoVecBufMut>::from_raw(raw) };
  drop(buf_li);
  assert_balanced(&made, &gone, 2);
}

#[test]
fn panic_restore_same_layout_read() {
  // Array token table.
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let arr: [TrackBuf; 3] = from_fn(|_| TrackBuf::new(&made, &gone, &budget));
  assert!(into_raw_panic(arr));
  assert_balanced(&made, &gone, 3);

  // Vector rewritten in place.
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Vec<TrackBuf> = (0..3)
    .map(|_| TrackBuf::new(&made, &gone, &budget))
    .collect();
  assert!(into_raw_panic(buf_li));
  assert_balanced(&made, &gone, 3);

  // Boxed slice rewritten in place.
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Box<[TrackBuf]> = (0..3)
    .map(|_| TrackBuf::new(&made, &gone, &budget))
    .collect();
  assert!(into_raw_panic(buf_li));
  assert_balanced(&made, &gone, 3);
}

#[test]
fn panic_restore_same_layout_write() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let arr: [TrackBuf; 3] = from_fn(|_| TrackBuf::new(&made, &gone, &budget));
  assert!(into_raw_mut_panic(arr));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Vec<TrackBuf> = (0..3)
    .map(|_| TrackBuf::new(&made, &gone, &budget))
    .collect();
  assert!(into_raw_mut_panic(buf_li));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Box<[TrackBuf]> = (0..3)
    .map(|_| TrackBuf::new(&made, &gone, &budget))
    .collect();
  assert!(into_raw_mut_panic(buf_li));
  assert_balanced(&made, &gone, 3);
}

#[test]
fn panic_restore_wide_layout_read() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let arr: [WideBuf; 3] = from_fn(|_| WideBuf::new(0, &made, &gone, &budget));
  assert!(into_raw_panic(arr));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Vec<WideBuf> = (0..3)
    .map(|_| WideBuf::new(0, &made, &gone, &budget))
    .collect();
  assert!(into_raw_panic(buf_li));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Box<[WideBuf]> = (0..3)
    .map(|_| WideBuf::new(0, &made, &gone, &budget))
    .collect();
  assert!(into_raw_panic(buf_li));
  assert_balanced(&made, &gone, 3);
}

#[test]
fn panic_restore_wide_layout_write() {
  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let arr: [WideBuf; 3] = from_fn(|_| WideBuf::new(0, &made, &gone, &budget));
  assert!(into_raw_mut_panic(arr));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Vec<WideBuf> = (0..3)
    .map(|_| WideBuf::new(0, &made, &gone, &budget))
    .collect();
  assert!(into_raw_mut_panic(buf_li));
  assert_balanced(&made, &gone, 3);

  let (made, gone) = count_new();
  let budget = Rc::new(Cell::new(1));
  let buf_li: Box<[WideBuf]> = (0..3)
    .map(|_| WideBuf::new(0, &made, &gone, &budget))
    .collect();
  assert!(into_raw_mut_panic(buf_li));
  assert_balanced(&made, &gone, 3);
}

/// Address used for a slot whose metadata was not reported.
const NO_ADDR: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));

/// Metadata of a slot that was not reported.
const ZERO_META: UdpPktMeta = UdpPktMeta {
  addr: NO_ADDR,
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// Fixed send batch backed by an array of read buffers.
struct SendBatch<const N: usize> {
  buf_li: [Vec<u8>; N],
  addr_li: [SocketAddr; N],
}

impl<const N: usize> SendBatch<N> {
  fn new(payload_li: [&[u8]; N], addr_li: [SocketAddr; N]) -> Self {
    Self {
      buf_li: payload_li.map(<[u8]>::to_vec),
      addr_li,
    }
  }
}

// SAFETY: the batch delegates datagram decomposition to the array scatter path,
// which keeps every owner token alive in `Raw`, and both destination slices are
// truncated to the same entry count.
unsafe impl<const N: usize> UdpBatch for SendBatch<N> {
  type Raw = <[Vec<u8>; N] as IoVecBuf>::Raw;

  fn batch_len(&self) -> usize {
    N
  }

  fn batch_cap(&self) -> usize {
    N
  }

  fn into_raw_batch(
    self,
    slice_li: &mut [IoSliceRaw],
    addr_li: &mut [SocketAddr],
  ) -> (Self::Raw, usize) {
    let wrote = N.min(slice_li.len()).min(addr_li.len());
    let (raw, _) = IoVecBuf::into_raw_vec(self.buf_li, &mut slice_li[..wrote]);
    for (dst, src) in addr_li[..wrote].iter_mut().zip(self.addr_li) {
      *dst = src;
    }
    (raw, wrote)
  }

  unsafe fn from_raw_batch(raw: Self::Raw) -> Self {
    Self {
      // SAFETY: forwarded from this method's contract.
      buf_li: unsafe { <[Vec<u8>; N] as IoVecBuf>::from_raw(raw) },
      addr_li: [NO_ADDR; N],
    }
  }
}

/// Capacity of one receive slot.
const RECV_CAP: usize = 32;

/// Fixed receive batch backed by an array of write buffers.
struct RecvBatch<const N: usize> {
  buf_li: [Vec<u8>; N],
  meta_li: [UdpPktMeta; N],
}

impl<const N: usize> RecvBatch<N> {
  fn new() -> Self {
    Self {
      buf_li: from_fn(|_| Vec::with_capacity(RECV_CAP)),
      meta_li: [ZERO_META; N],
    }
  }
}

// SAFETY: the batch delegates datagram decomposition to the array write path,
// and `set_batch_len` applies at most one metadata entry per live slot, keeping
// `batch_len` unchanged.
unsafe impl<const N: usize> UdpBatchMut for RecvBatch<N> {
  type Raw = <[Vec<u8>; N] as IoVecBufMut>::Raw;

  fn batch_len(&self) -> usize {
    N
  }

  fn batch_cap(&self) -> usize {
    N
  }

  fn into_raw_mut_batch(self, slice_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    let wrote = N.min(slice_li.len());
    let (raw, _) = IoVecBufMut::into_raw_mut_vec(self.buf_li, &mut slice_li[..wrote]);
    (raw, wrote)
  }

  unsafe fn from_raw_mut_batch(raw: Self::Raw) -> Self {
    Self {
      // SAFETY: forwarded from this method's contract.
      buf_li: unsafe { <[Vec<u8>; N] as IoVecBufMut>::from_raw(raw) },
      meta_li: [ZERO_META; N],
    }
  }

  unsafe fn set_batch_len(&mut self, meta_li: &[UdpPktMeta]) {
    for (slot, meta) in meta_li.iter().enumerate() {
      // SAFETY: the caller guarantees `meta.len` fits the slot capacity and
      // that every byte below it is initialized.
      unsafe { self.buf_li[slot].set_len(meta.len) };
      self.meta_li[slot] = *meta;
    }
    for (buf, meta) in self
      .buf_li
      .iter_mut()
      .zip(&mut self.meta_li)
      .skip(meta_li.len())
    {
      // SAFETY: a zero length always fits the slot capacity.
      unsafe { buf.set_len(0) };
      *meta = ZERO_META;
    }
  }
}

// `ecn` must fit in the existing tail padding.
assert_size!(UdpPktMeta, 48);

#[test]
fn udp_batch_decompose() {
  let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 1), 53));
  let batch = SendBatch::<2>::new([&b"one"[..], &b"two!"[..]], [addr, addr]);
  assert_eq!(UdpBatch::batch_len(&batch), 2);
  assert_eq!(batch.batch_cap(), 2);
  let mut slice_li = [IoSliceRaw::EMPTY; 2];
  let mut addr_li = [NO_ADDR; 2];
  let (raw, wrote) = batch.into_raw_batch(&mut slice_li, &mut addr_li);
  assert_eq!(wrote, 2);
  assert_eq!(addr_li[0], addr);
  // SAFETY: the entry stays valid while `raw` owns the datagram allocations.
  let first = unsafe { from_raw_parts(slice_li[0].ptr, slice_li[0].len) };
  assert_eq!(first, b"one");
  // SAFETY: the second entry stays valid for the same reason.
  let second = unsafe { from_raw_parts(slice_li[1].ptr, slice_li[1].len) };
  assert_eq!(second, b"two!");
  // SAFETY: `raw` came from the matching `into_raw_batch` call.
  let batch = unsafe { <SendBatch<2> as UdpBatch>::from_raw_batch(raw) };
  assert_eq!(batch.buf_li[1], b"two!");
}

#[test]
fn udp_batch_truncates_table() {
  let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 2), 53));
  let batch = SendBatch::<3>::new([&b"a"[..], &b"bb"[..], &b"ccc"[..]], [addr, addr, addr]);
  let mut slice_li = [IoSliceRaw::EMPTY; 3];
  let mut addr_li = [NO_ADDR];
  let (raw, wrote) = batch.into_raw_batch(&mut slice_li, &mut addr_li);
  // The shortest destination slice caps the batch at one entry.
  assert_eq!(wrote, 1);
  assert_eq!(addr_li[0], addr);
  // Entries past the reported count stay untouched.
  assert!(slice_li[1].ptr.is_null());
  assert!(slice_li[2].ptr.is_null());
  // SAFETY: `raw` came from the matching `into_raw_batch` call.
  let batch = unsafe { <SendBatch<3> as UdpBatch>::from_raw_batch(raw) };
  assert_eq!(batch.buf_li[2], b"ccc");
}

#[test]
fn udp_batch_empty_addr_table() {
  let batch = SendBatch::<2>::new([&b"a"[..], &b"bb"[..]], [NO_ADDR; 2]);
  let mut slice_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = batch.into_raw_batch(&mut slice_li, &mut []);
  assert_eq!(wrote, 0);
  assert!(slice_li[0].ptr.is_null());
  // SAFETY: `raw` came from the matching `into_raw_batch` call.
  let _ = unsafe { <SendBatch<2> as UdpBatch>::from_raw_batch(raw) };
}

#[test]
fn udp_batch_mut_round_trip() {
  let batch = RecvBatch::<3>::new();
  let mut slice_li = [IoSliceMutRaw::EMPTY; 3];
  let (raw, wrote) = batch.into_raw_mut_batch(&mut slice_li);
  assert_eq!(wrote, 3);
  assert_eq!(slice_li[0].len, RECV_CAP);
  // SAFETY: every entry covers the capacity of its live slot.
  unsafe {
    copy_nonoverlapping(b"ab".as_ptr(), slice_li[0].ptr, 2);
    copy_nonoverlapping(b"cde".as_ptr(), slice_li[1].ptr, 3);
  }
  // SAFETY: `raw` came from the matching `into_raw_mut_batch` call.
  let mut batch = unsafe { <RecvBatch<3> as UdpBatchMut>::from_raw_mut_batch(raw) };
  let addr0 = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 7));
  let meta_li = [
    UdpPktMeta {
      addr: addr0,
      len: 2,
      gso_seg: 1400,
      ecn: 1,
      truncated: false,
    },
    UdpPktMeta {
      addr: addr0,
      len: 3,
      gso_seg: 0,
      ecn: 3,
      truncated: false,
    },
  ];
  // SAFETY: the payload bytes up to each reported length were written above.
  unsafe { batch.set_batch_len(&meta_li) };
  // The metadata never shrinks the batch itself.
  assert_eq!(batch.batch_len(), 3);
  assert_eq!(batch.buf_li[0].as_slice(), b"ab");
  assert_eq!(batch.buf_li[1].as_slice(), b"cde");
  assert!(batch.buf_li[2].is_empty());
  assert_eq!(batch.meta_li[0].ecn, 1);
  assert_eq!(batch.meta_li[0].gso_seg, 1400);
  assert_eq!(batch.meta_li[1].ecn, 3);
  assert_eq!(batch.meta_li[2], ZERO_META);
}

#[test]
fn udp_batch_mut_truncates_table() {
  let batch = RecvBatch::<3>::new();
  let mut slice_li = [IoSliceMutRaw::EMPTY];
  let (raw, wrote) = batch.into_raw_mut_batch(&mut slice_li);
  assert_eq!(wrote, 1);
  assert_eq!(slice_li[0].len, RECV_CAP);
  // SAFETY: `raw` came from the matching `into_raw_mut_batch` call.
  let mut batch = unsafe { <RecvBatch<3> as UdpBatchMut>::from_raw_mut_batch(raw) };
  // SAFETY: a zero length always fits the slot capacity.
  unsafe { batch.set_batch_len(&[]) };
  assert_eq!(batch.batch_len(), 3);
  assert!(batch.buf_li.iter().all(Vec::is_empty));
  assert!(batch.meta_li.iter().all(|meta| *meta == ZERO_META));

  let batch = RecvBatch::<2>::new();
  let (raw, wrote) = batch.into_raw_mut_batch(&mut []);
  assert_eq!(wrote, 0);
  // SAFETY: `raw` came from the matching `into_raw_mut_batch` call.
  let _ = unsafe { <RecvBatch<2> as UdpBatchMut>::from_raw_mut_batch(raw) };
}
