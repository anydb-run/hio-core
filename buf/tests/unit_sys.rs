//! Page-size and alignment tests for the private `sys` helpers.

use hio_buf::{
  __io_align_with as io_align_with, __round_down_with as round_down_with,
  __round_up_with as round_up_with, ALIGN_4K, io_align, page_byte, page_round_down, page_round_up,
};

/// The page-parameterized rounding behind `page_round_up`/`page_round_down`
/// must agree for the 4 KB, 16 KB and 64 KB base pages.
#[test]
fn page_rounding_covers_4k_16k_and_64k_page() {
  for &page in &[4 * 1024usize, 16 * 1024, 64 * 1024] {
    assert_eq!(round_up_with(0, page), 0);
    assert_eq!(round_up_with(1, page), page);
    assert_eq!(round_up_with(page - 1, page), page);
    assert_eq!(round_up_with(page, page), page);
    assert_eq!(round_up_with(page + 1, page), 2 * page);
    assert_eq!(round_up_with(3 * page - 1, page), 3 * page);

    assert_eq!(round_down_with(0, page), 0);
    assert_eq!(round_down_with(1, page), 0);
    assert_eq!(round_down_with(page - 1, page), 0);
    assert_eq!(round_down_with(page, page), page);
    assert_eq!(round_down_with(page + 1, page), page);
    assert_eq!(round_down_with(3 * page - 1, page), 2 * page);
  }
}

/// `io_align` never drops below the 4 KB direct-I/O floor.
#[test]
fn io_alignment_covers_4k_16k_and_64k_page() {
  assert_eq!(io_align_with(4 * 1024), 4 * 1024);
  assert_eq!(io_align_with(16 * 1024), 16 * 1024);
  assert_eq!(io_align_with(64 * 1024), 64 * 1024);
  assert_eq!(io_align_with(1024), ALIGN_4K);
}

/// Rounding an unrepresentable length saturates instead of wrapping.
#[test]
fn page_round_up_saturates() {
  assert_eq!(round_up_with(usize::MAX, 4 * 1024), usize::MAX);
  assert_eq!(round_up_with(usize::MAX, 16 * 1024), usize::MAX);
  assert_eq!(round_up_with(usize::MAX, 64 * 1024), usize::MAX);
}

/// Live host helpers stay consistent with the probed base page size.
#[test]
fn live_page_helpers_match_host_page() {
  let page = page_byte();
  assert!(page.is_power_of_two());
  assert_eq!(io_align(), page.max(ALIGN_4K));
  assert_eq!(page_round_up(0), 0);
  assert_eq!(page_round_up(1), page);
  assert_eq!(page_round_up(page - 1), page);
  assert_eq!(page_round_up(page), page);
  assert_eq!(page_round_up(page + 1), 2 * page);
  assert_eq!(page_round_down(page - 1), 0);
  assert_eq!(page_round_down(page), page);
  assert_eq!(page_round_down(page + 1), page);
  assert_eq!(page_round_down(3 * page - 1), 2 * page);
}
