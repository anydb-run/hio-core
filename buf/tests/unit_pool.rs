//! Dead-pool header cache behaviour.

use hio_buf::{BufPool, SizeClass};

/// A header returning after the last handle vanished is freed, not cached.
#[test]
fn dead_pool_frees_a_returning_shared_header() {
  let pool = BufPool::new();
  let probe = pool.__probe();
  let mut buf = pool.alloc(SizeClass::K1);
  // SAFETY: only the first byte is written and then published.
  unsafe { buf.as_uninit_mut()[0].write(1) };
  // SAFETY: the write above initialized the first byte.
  unsafe { buf.set_len(1) };
  let frozen = buf.freeze();
  drop(pool);

  // The frozen buffer still holds the pool state, so the weak probe upgrades
  // even though every user handle is gone.
  let inner = probe
    .upgrade()
    .expect("the frozen buffer keeps the pool alive");
  assert_eq!(inner.handle_cnt(), 0);
  assert_eq!(inner.cached_hdr_cnt(), 0);
  drop(frozen);
  // Without the guard the returning header would re-grow the cache; the pool
  // only releases it again when its own allocation drops.
  assert_eq!(
    inner.cached_hdr_cnt(),
    0,
    "a dead pool must not cache the header"
  );
}
