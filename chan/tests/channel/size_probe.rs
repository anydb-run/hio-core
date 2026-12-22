//! Layout guards for the shared selector state and the channel kernel.

use std::mem::size_of;

use hio_chan::{mpmc, sel_state::SelState, shared::ChanShared, spsc};

#[test]
fn selector_and_shared_kernel_stay_compact() {
  assert!(
    size_of::<SelState>() <= 256,
    "SelState grew past its pinned 256-byte budget"
  );
  assert!(
    size_of::<ChanShared<mpmc::Null>>() <= 512,
    "Null channel kernel grew past four cache lines"
  );
  assert!(
    size_of::<ChanShared<spsc::Ring<u8>>>() <= 1024,
    "SPSC channel kernel grew past eight cache lines"
  );
}
