//! Reclaim-span tests for the private `PageArena` helper.

use hio_buf::{__discard_span as discard_span, __reuse_span as reuse_span};

/// The reclaim span is a pure function of the requested range and the base
/// page, so the 4 KB and 16 KB hosts are both pinned without mapping memory.
#[test]
fn discard_span_covers_whole_base_page() {
  for &page in &[4 * 1024usize, 16 * 1024] {
    // A whole page, or a run of them, maps one-to-one.
    assert_eq!(discard_span(0, page, page), Some((0, page)));
    assert_eq!(discard_span(0, 3 * page, page), Some((0, 3 * page)));
    // A range below, between, or ending inside a page covers none.
    assert_eq!(discard_span(0, page - 1, page), None);
    assert_eq!(discard_span(1, page - 1, page), None);
    assert_eq!(discard_span(1, page, page), None);
    assert_eq!(discard_span(page - 1, page, page), None);
    // Both sub-page edges are trimmed inward.
    assert_eq!(discard_span(1, 2 * page - 1, page), Some((page, 2 * page)));
    assert_eq!(
      discard_span(page - 1, 2 * page, page),
      Some((page, 2 * page))
    );
  }
}

/// The reuse span rounds outward so any touched sub-page span covers whole
/// kernel pages inside the mapping limit.
#[test]
fn reuse_span_rounds_outward_to_whole_base_page() {
  for &page in &[4 * 1024usize, 16 * 1024] {
    let limit = 4 * page;
    assert_eq!(reuse_span(0, 0, page, limit), None);
    assert_eq!(reuse_span(0, 1, page, limit), Some((0, page)));
    assert_eq!(reuse_span(1, page - 1, page, limit), Some((0, page)));
    assert_eq!(reuse_span(1, page, page, limit), Some((0, 2 * page)));
    assert_eq!(
      reuse_span(page - 1, 2 * page, page, limit),
      Some((0, 3 * page))
    );
  }
}
