//! Task header layout: the context identifier fills the former padding.

use core::{future::Ready, mem::offset_of, ptr::NonNull};

use hio_trait::DropTicket;

use super::*;
use crate::task::access::ctx_id_of;

/// Scheduler that never queues and refuses every ticket.
#[derive(Clone)]
struct DummySched;

impl TaskSched for DummySched {
  fn schedule_local(&self, _hdr: NonNull<TaskHdr>) {}

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    Err(ticket)
  }
}

#[test]
fn ctx_id_lives_in_the_trailing_padding() {
  assert_eq!(offset_of!(TaskHdr, ctx_id), 52);

  let hdr = TaskHdr::new(
    &TaskCell::<Ready<()>, DummySched>::VTABLE,
    7,
    1,
    true,
    0xDEAD_BEEF,
  );
  assert_eq!(ctx_id_of(NonNull::from(&hdr)), 0xDEAD_BEEF);
}
