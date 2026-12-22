//! Loop-owned managed buffer pool shared by every network backend.

use core::{mem::MaybeUninit, ops::Deref};

use hio_trait::{ErrorKind, IoBuf, IoBufMut, IoError, IoResult, SetLen, assert_size};

use crate::pool::{BufPool, PooledBuf, SizeClass};

/// Handle to one managed buffer pool owned by a loop.
pub struct ManagedBufPool {
  /// Arenas serving the blocks. `BufPool` already shares its state through one
  /// `Rc`, so holding it by value avoids a second pointer hop per allocation.
  pool: BufPool,
  /// Buffers the pool may hand out at once.
  buf_cap: u16,
  /// Visible capacity ceiling of every buffer handed out by [`Self::acquire`].
  buf_len: u32,
  /// Size class covering `buf_len`, resolved once at construction.
  class: SizeClass,
}

impl ManagedBufPool {
  /// Validated constructor for one managed pool.
  ///
  /// # Errors
  ///
  /// Returns [`ErrorKind::InvalidInput`] when `buf_cap` or `buf_len` is zero,
  /// or when no size class can hold `buf_len`.
  #[inline]
  pub fn try_new(pool: BufPool, buf_cap: u16, buf_len: u32) -> IoResult<Self> {
    let class = SizeClass::for_size(buf_len as usize)
      .filter(|_| buf_cap != 0 && buf_len != 0)
      .ok_or_else(|| IoError::new(ErrorKind::InvalidInput))?;
    Ok(Self {
      pool,
      buf_cap,
      buf_len,
      class,
    })
  }

  /// Buffers the pool may hand out at once.
  #[inline]
  pub fn buf_cap(&self) -> u16 {
    self.buf_cap
  }

  /// Requested visible length of every buffer.
  #[inline]
  pub fn buf_len(&self) -> u32 {
    self.buf_len
  }

  /// Buffers currently rented under this pool's configured size class.
  #[inline]
  pub fn live_buf_cnt(&self) -> usize {
    self.pool.live_block_cnt(self.class)
  }

  /// Blocks of `class` currently rented from the backing pool.
  #[inline]
  pub fn live_block_cnt(&self, class: SizeClass) -> usize {
    self.pool.live_block_cnt(class)
  }

  /// Arenas currently mapped by the backing pool.
  #[inline]
  pub fn total_arena_cnt(&self) -> usize {
    self.pool.total_arena_cnt()
  }

  /// Bytes currently mapped by the backing pool.
  #[inline]
  pub fn mapped_byte_cnt(&self) -> usize {
    self.pool.mapped_byte_cnt()
  }

  /// Borrows one block of `class` with the whole block as its capacity ceiling.
  ///
  /// This explicit path bypasses the `buf_cap` budget and the `buf_len` ceiling:
  /// the caller names the class it wants and receives the full block.
  #[inline]
  pub fn alloc_class(&self, class: SizeClass) -> ManagedBuf {
    self.borrow(class, class.block_size())
  }

  /// Borrows one block covering the requested buffer length.
  ///
  /// The handle exposes at most `buf_len` bytes to the kernel, so every backend
  /// offers the same receive window even when the covering size class is larger.
  ///
  /// # Errors
  ///
  /// Returns [`ErrorKind::WouldBlock`] once `buf_cap` blocks of the class are
  /// already borrowed, counting blocks the kernel still owns.
  #[inline]
  pub fn acquire(&self) -> IoResult<ManagedBuf> {
    if self.pool.live_block_cnt(self.class) >= usize::from(self.buf_cap) {
      return Err(IoError::would_block());
    }
    Ok(self.borrow(self.class, self.buf_len as usize))
  }

  /// Borrows a block of `class` with `cap` as its visible ceiling.
  #[inline]
  fn borrow(&self, class: SizeClass, cap: usize) -> ManagedBuf {
    ManagedBuf {
      buf: self.pool.alloc(class),
      cap: cap as u32,
    }
  }
}

/// Buffer borrowed from a [`ManagedBufPool`] and returned on drop.
///
/// The wrapper owns no storage of its own: every decomposition hands the
/// pooled block's own token to the kernel, so a managed receive reaches the
/// kernel without an intermediate allocation.
pub struct ManagedBuf {
  /// Block borrowed from the shared pool.
  buf: PooledBuf,
  /// Visible capacity ceiling, at most the block size.
  cap: u32,
}

#[cfg(target_pointer_width = "64")]
assert_size!(ManagedBuf, 32);
#[cfg(not(target_pointer_width = "64"))]
assert_size!(ManagedBuf, 20);

impl ManagedBuf {
  /// Visible initialized byte count.
  #[inline]
  pub fn len(&self) -> usize {
    self.buf.len()
  }

  /// Visible capacity ceiling, initialized and not.
  #[inline]
  pub fn cap(&self) -> usize {
    self.cap as usize
  }

  /// Whether no byte is visible.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.buf.is_empty()
  }

  /// Size class of the block.
  #[inline]
  pub fn class(&self) -> SizeClass {
    self.buf.class()
  }

  /// Visible initialized bytes.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    self.buf.as_slice()
  }
}

impl Deref for ManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.buf.as_slice()
  }
}

impl AsRef<[u8]> for ManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.buf.as_slice()
  }
}

// SAFETY: the pooled block never moves while the pool keeps its arena mapped,
// and the wrapper forwards both decomposition directions unchanged, so the
// token owns exactly the allocation the kernel was offered.
unsafe impl IoBuf for ManagedBuf {
  type Raw = (<PooledBuf as IoBuf>::Raw, u32);

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.buf.as_slice()
  }

  #[inline]
  fn buf_ptr(&self) -> *const u8 {
    self.buf.as_ptr()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let (raw, ptr, len) = IoBuf::into_raw(self.buf);
    ((raw, self.cap), ptr, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: the token comes from one decomposition of this wrapper, which
    // always delegates to the pooled block.
    let (raw, cap) = raw;
    // SAFETY: `raw` is the pooled token from the same decomposition.
    let buf = unsafe { <PooledBuf as IoBuf>::from_raw(raw) };
    Self { buf, cap }
  }
}

// SAFETY: the pooled block represents any prefix up to its capacity, and the
// caller guarantees that every byte below the new length is initialized. The
// handle never publishes more than the pooled block's own capacity.
unsafe impl SetLen for ManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { SetLen::set_len(&mut self.buf, len) };
  }
}

// SAFETY: `as_uninit` exposes the whole block from the owner's own base
// address up to the visible ceiling, and `into_raw_mut` moves the whole owner
// into the pooled token.
unsafe impl IoBufMut for ManagedBuf {
  /// # Safety
  /// The visible prefix must stay initialized until the next `set_len` or
  /// `into_raw_mut`.
  #[inline]
  unsafe fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let cap = self.cap();
    // SAFETY: forwarded from this method's contract to the pooled block, whose
    // own capacity covers the visible ceiling.
    unsafe { &mut IoBufMut::as_uninit(&mut self.buf)[..cap] }
  }

  #[inline]
  fn buf_mut_ptr(&mut self) -> *mut u8 {
    self.buf.as_mut_ptr()
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.cap()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let (raw, ptr, _) = IoBufMut::into_raw_mut(self.buf);
    ((raw, self.cap), ptr, self.cap as usize)
  }
}
