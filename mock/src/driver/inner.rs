//! Shared state and operation loop of the mock driver.

use std::{
  collections::VecDeque,
  io,
  mem::take,
  slice,
  task::{Poll, Waker},
};

use hio_slab::{CompleteAction, SlotKey, SlotState};
use hio_trait::IoResult;

use super::*;
use crate::{clock::NS_PER_MS, error::err};

/// Rebuilds writable views over a raw scatter list.
///
/// # Safety
///
/// Every entry addresses one vector element kept alive by its op until
/// completion, and entries never overlap.
#[expect(
  clippy::needless_lifetimes,
  clippy::mut_from_ref,
  reason = "the table is shared but every entry owns distinct raw buffer bytes"
)]
unsafe fn view_mut_li<'a>(slice_li: &'a [IoSliceMutRaw]) -> Vec<&'a mut [u8]> {
  slice_li
    .iter()
    .map(|entry| {
      if entry.len == 0 {
        return &mut [] as &mut [u8];
      }
      // SAFETY: upheld by this function's contract.
      unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) }
    })
    .collect()
}

/// Rebuilds read-only views over a raw gather list.
///
/// # Safety
///
/// Every entry addresses one gather element kept alive by its op until
/// completion, and entries never overlap.
#[expect(
  clippy::needless_lifetimes,
  reason = "explicit lifetime binds the views to the op-owned table"
)]
unsafe fn view_li<'a>(slice_li: &'a [IoSliceRaw]) -> Vec<&'a [u8]> {
  slice_li
    .iter()
    .map(|entry| {
      if entry.len == 0 {
        return &[] as &[u8];
      }
      // SAFETY: upheld by this function's contract.
      unsafe { slice::from_raw_parts(entry.ptr, entry.len) }
    })
    .collect()
}

impl MockInner {
  /// Registers one readiness waiter, keeping a single waker per task.
  pub(crate) fn park_read_waker(&mut self, waker: &Waker) {
    if !self.read_waker_li.iter().any(|held| held.will_wake(waker)) {
      self.read_waker_li.push(waker.clone());
    }
  }

  /// Takes every parked readiness waiter so the caller can wake them outside
  /// the driver borrow.
  pub(crate) fn take_read_waker_li(&mut self) -> Vec<Waker> {
    take(&mut self.read_waker_li)
  }

  /// Releases one endpoint and keeps the extended telemetry exact.
  pub(crate) fn close_ep(&mut self, ep_id: u64) {
    let (_, reclaimed) = self.net.close_ep_reclaim(ep_id);
    if reclaimed > 0 {
      self.ext_stat.active_pass_handle_cnt = self
        .ext_stat
        .active_pass_handle_cnt
        .saturating_sub(reclaimed);
    }
  }

  /// Queues one operation, either directly in flight or in the staged queue.
  pub(crate) fn submit(&mut self, data: OpData, ptr: *mut u8, len: usize) -> SlotKey {
    let key = self.slab.alloc(0, 0);
    let due_ns = self.clock.now_ns();
    self.chaos.stat.submit_cnt += 1;
    let op = PendingOp {
      key,
      data,
      ptr,
      len,
      due_ns,
      canceled: false,
    };
    if self.cfg.submit_all {
      self.stage_in_flight(op);
    } else {
      self.staged_sq.push_back(op);
    }
    key
  }

  /// Appends one operation to the in-flight list and its position index.
  pub(super) fn stage_in_flight(&mut self, op: PendingOp) {
    self.op_pos_map.insert(op.key, self.in_flight_li.len());
    self.in_flight_li.push(op);
  }

  /// Moves queued operations into the in-flight list.
  pub(super) fn flush(&mut self) -> usize {
    let cap = if self.cfg.submit_all {
      self.staged_sq.len()
    } else {
      self.cfg.sq_cap as usize
    };
    let n = cap.min(self.staged_sq.len());
    for _ in 0..n {
      if let Some(op) = self.staged_sq.pop_front() {
        self.stage_in_flight(op);
      }
    }
    n
  }

  /// Flushes and runs one loop step.
  pub(super) fn tick(&mut self) -> (usize, Vec<Waker>) {
    self.flush();
    self.step()
  }

  /// Delivers every completion that is due now.
  pub(super) fn step(&mut self) -> (usize, Vec<Waker>) {
    let mut waker_li = Vec::new();
    self.net.bump_read_gen();
    self.clock.step_tick(NS_PER_MS);
    let now = self.clock.now_ns();
    self.fs.set_now_ns(now);
    self.drain_unadopted();
    self.deliver_stale(now);
    let notif_cnt = self.deliver_notif(now, &mut waker_li);
    let done_cnt = self.run_in_flight(now, &mut waker_li) + notif_cnt;
    // A peer write, shutdown or close may have made a parked readiness waiter
    // runnable during this step, so every registered waiter is woken here
    // instead of relying on a caller to poll again.
    waker_li.append(&mut self.read_waker_li);
    let every = self.chaos.cfg.reclaim_every_tick;
    if every != 0 && self.clock.tick_cnt().is_multiple_of(u64::from(every)) {
      self.reclaim_now();
    }
    (done_cnt, waker_li)
  }

  /// Releases endpoints whose accepted handle was dropped before adoption.
  pub(super) fn drain_unadopted(&mut self) {
    let ep_li = net_mod::drain_released(&self.unadopted);
    for ep_id in ep_li {
      let (closed, reclaimed) = self.net.close_ep_reclaim(ep_id);
      if reclaimed > 0 {
        self.ext_stat.active_pass_handle_cnt = self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_sub(reclaimed);
      }
      if closed {
        self.chaos.stat.orphan_drop_cnt += 1;
      }
    }
  }

  /// Runs the idle reclamation once.
  pub(super) fn reclaim_now(&mut self) -> usize {
    let now = self.clock.now_ns();
    let n = self.slab.reclaim_idle(now);
    self.chaos.stat.reclaim_page_cnt += n as u64;
    n
  }

  /// Delivers late completions and discards those whose slot was recycled.
  pub(super) fn deliver_stale(&mut self, now: u64) {
    let mut idx = 0;
    while idx < self.stale_li.len() {
      if self.stale_li[idx].due_ns > now {
        idx += 1;
        continue;
      }
      let stale = self.stale_li.swap_remove(idx);
      let matched = self.slab.get_checked_mut(stale.key).is_some();
      // Generation guards make a stale key hitting a live slot unreachable,
      // so the release path only keeps counting instead of panicking on it.
      debug_assert!(!matched, "stale CQE matched live slot");
      self.chaos.stat.stale_cqe_ignored_cnt += 1;
    }
  }

  /// Delivers zero-copy notification completions that are due now.
  pub(super) fn deliver_notif(&mut self, now: u64, waker_li: &mut Vec<Waker>) -> usize {
    let mut done_cnt = 0;
    let mut idx = 0;
    while idx < self.notif_li.len() {
      if self.notif_li[idx].due_ns > now {
        idx += 1;
        continue;
      }
      let notif = self.notif_li.swap_remove(idx);
      if notif.len > 0 && self.slab.get_checked(notif.key).is_some() {
        // SAFETY: the notification is delivered while the owner token of the
        // sent buffer is still alive, either in the polling future or in the
        // orphan context released by `complete_notif` below, so the byte is
        // readable and the address keeps its provenance.
        let _ = unsafe { notif.ptr.read() };
      }
      let action = self
        .slab
        .get_checked_mut(notif.key)
        .map(|slot| slot.complete_notif());
      self.chaos.stat.zc_notif_cnt += 1;
      done_cnt += 1;
      match action {
        Some(CompleteAction::Wake(waker)) => waker_li.push(waker),
        Some(CompleteAction::ReleaseSlot) => {
          self.side_res_map.remove(&notif.key);
          if self.slab.free(notif.key) {
            self.maybe_stale(notif.key);
          }
          self.chaos.stat.orphan_drop_cnt += 1;
        }
        _ => {}
      }
    }
    done_cnt
  }

  /// Completes every in-flight operation that is due and ready now.
  ///
  /// Every due operation is collected once per step as a candidate, and
  /// `op_pos_map` resolves each candidate back to its index without the linear
  /// position scan the previous per-completion search cost. A completion can
  /// consume another candidate's readiness or unblock a waiting one, so an
  /// unready candidate rotates to the back for a re-check and the re-check
  /// budget refreshes after every completion; the drain ends when a full pass
  /// completes nothing, exactly when the previous full scan would have.
  pub(super) fn run_in_flight(&mut self, now: u64, waker_li: &mut Vec<Waker>) -> usize {
    let mut done_cnt = 0;
    let mut ready: VecDeque<SlotKey> = self
      .in_flight_li
      .iter()
      .filter(|op| op.due_ns <= now)
      .map(|op| op.key)
      .collect();
    // Candidates the pass may still re-check before it proves nothing is due.
    let mut budget = ready.len();
    while budget > 0 {
      let Some(key) = ready.pop_front() else {
        break;
      };
      budget -= 1;
      let Some(idx) = self.op_pos_map.get(&key).copied() else {
        // The operation completed earlier in this step; drop the stale entry.
        continue;
      };
      let op = &self.in_flight_li[idx];
      // A `WouldBlock` retry was rescheduled to a later tick; it must not run
      // again before its backoff expires, even when it was re-popped by key.
      if op.due_ns > now {
        continue;
      }
      if !self.is_op_ready(op) {
        // Readiness may return after a later completion, so rotate the
        // candidate back for a re-check.
        ready.push_back(key);
        continue;
      }
      let mut pick = idx;
      let reorder_pct = self.chaos.cfg.reorder_pct;
      if self.chaos.roll_pct(reorder_pct) {
        let cand = self.chaos.pick_idx(self.in_flight_li.len());
        let op = &self.in_flight_li[cand];
        if op.due_ns <= now && self.is_op_ready(op) {
          pick = cand;
          self.chaos.stat.reorder_cnt += 1;
        }
      }
      if pick != idx {
        // Reordering only changes completion order: the original candidate is
        // still due and ready, so it rejoins this pass instead of slipping to
        // the next step.
        ready.push_back(key);
      }
      let op = self.in_flight_li.swap_remove(pick);
      self.op_pos_map.remove(&op.key);
      if let Some(moved) = self.in_flight_li.get(pick) {
        self.op_pos_map.insert(moved.key, pick);
      }
      if self.complete_op(op, waker_li) {
        done_cnt += 1;
        // A completion can unblock any candidate, so the re-check budget
        // resets.
        budget = ready.len();
      } else if pick != idx {
        // The deferred write rescheduled itself; the original candidate still
        // deserves its re-check this pass.
        budget += 1;
      }
    }
    done_cnt
  }

  /// Whether an operation can make progress, or must keep waiting.
  pub(super) fn is_op_ready(&self, op: &PendingOp) -> bool {
    if op.canceled {
      return true;
    }
    match &op.data {
      OpData::Accept { ep_id } => !self.accept_err_li.is_empty() || self.net.accept_ready(*ep_id),
      OpData::Recv { ep_id } | OpData::RecvVec { ep_id, .. } | OpData::RecvPeek { ep_id } => {
        self.net.read_ready(*ep_id)
      }
      OpData::UdsRecvHandle { ep_id } => self.net.pass_ready(*ep_id),
      OpData::UdpRecv { ep_id }
      | OpData::UdpRecvBatch { ep_id, .. }
      | OpData::UdpRecvVec { ep_id, .. } => self.net.udp_recv_ready(*ep_id),
      OpData::UdpRecvConnected { ep_id } => self.net.udp_recv_connected_ready(*ep_id),
      _ => true,
    }
  }

  /// Executes one operation and applies its completion to the slot.
  ///
  /// Returns `true` when the operation really completed, and `false` when a
  /// full stream pipe deferred it to a later tick.
  pub(super) fn complete_op(&mut self, op: PendingOp, waker_li: &mut Vec<Waker>) -> bool {
    // A zero-copy send holds its buffer until the kernel posts `NOTIF`, whether
    // or not the userspace future was dropped in the meantime.
    let zero_copy = matches!(op.data, OpData::SendZc { .. });
    let delay = if zero_copy {
      self.chaos.notif_delay()
    } else {
      0
    };
    let now = self.clock.now_ns();
    let want = if op.canceled || !op.data.is_transfer() {
      op.len
    } else {
      self.transfer_len(&op)
    };
    let outcome = if op.canceled {
      Err(interrupted())
    } else {
      self.exec_op(&op, want)
    };
    // A full stream pipe parks the write the way a real backend parks on
    // socket buffer pressure: the op is retried one virtual tick later and the
    // `WouldBlock` never reaches the caller.
    if !op.canceled
      && op.data.is_stream_write()
      && matches!(&outcome, Err(e) if e.kind() == io::ErrorKind::WouldBlock)
    {
      let mut retry = op;
      retry.due_ns = now.saturating_add(NS_PER_MS);
      let idx = self.in_flight_li.len();
      self.op_pos_map.insert(retry.key, idx);
      self.in_flight_li.push(retry);
      return false;
    }
    self.chaos.stat.complete_cnt += 1;
    let res = match &outcome {
      // The descriptor result field is 32 bit, so a transfer longer than
      // `i32::MAX` saturates instead of silently wrapping to a negative count.
      Ok(OpDone::Len(len)) => i32::try_from(*len).unwrap_or(i32::MAX),
      Ok(_) => 0,
      Err(_) => -1,
    };
    // One lookup decides everything: the completion and the side result only
    // land while the slot is still live.
    let Some(slot) = self.slab.get_checked_mut(op.key) else {
      return true;
    };
    self.side_res_map.insert(op.key, outcome);
    let armed = zero_copy
      && matches!(
        slot.state(),
        SlotState::Submitted | SlotState::Waiting | SlotState::Orphan
      );
    let action = slot.complete(res, 0, zero_copy);
    if armed {
      // The first completion of a zero-copy send never wakes the future; the
      // notification is delivered at least one tick later so the buffer stays
      // borrowed across a loop turn.
      self.chaos.stat.zc_more_cnt += 1;
      let notif_delay = delay;
      let due_ns = now.saturating_add(u64::from(notif_delay).saturating_mul(NS_PER_MS));
      self.notif_li.push(PendingNotif {
        key: op.key,
        ptr: op.ptr.cast_const(),
        len: want,
        due_ns,
      });
    }
    match action {
      CompleteAction::Wake(waker) => waker_li.push(waker),
      CompleteAction::ReleaseSlot => {
        self.side_res_map.remove(&op.key);
        if self.slab.free(op.key) {
          self.maybe_stale(op.key);
        }
        self.chaos.stat.orphan_drop_cnt += 1;
      }
      CompleteAction::None => {}
    }
    true
  }

  /// Applies the short-transfer fault to a read or write request.
  pub(super) fn transfer_len(&mut self, op: &PendingOp) -> usize {
    if op.len == 0 {
      return op.len;
    }
    let pct = self.chaos.cfg.short_io_pct;
    if !self.chaos.roll_pct(pct) {
      return op.len;
    }
    let max_len = self.chaos.cfg.short_max_len;
    let short = self.chaos.short_len(max_len).min(op.len);
    if short < op.len {
      self.chaos.stat.short_io_cnt += 1;
    }
    short
  }

  /// Runs the requested file-system or network operation.
  pub(super) fn exec_op(&mut self, op: &PendingOp, want: usize) -> IoResult<OpDone> {
    match &op.data {
      OpData::Open { path, opt } => self.fs.file_open(path, *opt).map(OpDone::File),
      OpData::Read { file_id, off } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        if !data.is_empty() {
          // SAFETY: `op.ptr` came from `IoBufMut::into_raw_mut` on a buffer whose
          // owner is alive in the future or in the slot context until this
          // completion, and `data.len() <= want <= capacity`.
          unsafe { op.ptr.copy_from_nonoverlapping(data.as_ptr(), data.len()) };
        }
        Ok(OpDone::Len(data.len()))
      }
      OpData::Write { file_id, off } => {
        // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer whose owner
        // stays alive until this completion, and `want <= len`.
        let data = unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) };
        self.fs.file_write_at(*file_id, *off, data).map(OpDone::Len)
      }
      OpData::Sync { file_id } => self.fs.file_sync(*file_id).map(|()| OpDone::Unit),
      OpData::SetLen { file_id, len } => {
        self.fs.file_set_len(*file_id, *len).map(|()| OpDone::Unit)
      }
      OpData::Alloc { file_id, off, len } => self
        .fs
        .file_alloc(*file_id, *off, *len)
        .map(|()| OpDone::Unit),
      OpData::Advise {
        file_id,
        off,
        len,
        mode,
      } => self
        .fs
        .file_advise(*file_id, *off, *len, *mode)
        .map(|()| OpDone::Unit),
      OpData::StatFile { file_id } => self.fs.file_stat(*file_id).map(OpDone::Stat),
      OpData::StatPath { path } => self.fs.fs_stat(path).map(OpDone::Stat),
      OpData::Mkdir { path } => self.fs.fs_mkdir(path).map(|()| OpDone::Unit),
      OpData::MkdirAll { path } => self.fs.fs_mkdir_all(path).map(|()| OpDone::Unit),
      OpData::Unlink { path } => self.fs.fs_unlink(path).map(|()| OpDone::Unit),
      OpData::Rmdir { path } => self.fs.fs_rmdir(path).map(|()| OpDone::Unit),
      OpData::Rename { src, dst } => self.fs.fs_rename(src, dst).map(|()| OpDone::Unit),
      OpData::SyncDir { path } => self.fs.fs_sync_dir(path).map(|()| OpDone::Unit),
      OpData::ReadDir { path } => self.fs.fs_read_dir(path).map(OpDone::Entry),
      OpData::Accept { ep_id } => {
        if let Some(err) = self.accept_err_li.pop_front() {
          return Err(err);
        }
        let (ep_id, addr) = self.net.accept(*ep_id)?;
        Ok(OpDone::Accept(ep_id, addr))
      }
      OpData::ConnectTcp { ep_id, addr } => {
        self.net.connect_tcp(*ep_id, *addr).map(|()| OpDone::Unit)
      }
      OpData::ConnectUds { ep_id, path } => {
        self.net.connect_uds(*ep_id, path).map(|()| OpDone::Unit)
      }
      OpData::Recv { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          // A zero-length receive never dereferences the raw pointer.
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses the whole capacity of a writable buffer
          // kept alive until this completion, and `want` never exceeds it.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        self.net.read_stream(*ep_id, dst).map(OpDone::Len)
      }
      OpData::RecvVec { ep_id, slice_li } => {
        // SAFETY: the op keeps every vector element alive and non-overlapping
        // until this completion.
        let mut view_li = unsafe { view_mut_li(slice_li) };
        self
          .net
          .read_stream_vec(*ep_id, &mut view_li, want)
          .map(OpDone::Len)
      }
      OpData::Send { ep_id } | OpData::SendZc { ep_id } => {
        let data: &[u8] = if want == 0 {
          // A zero-length send never dereferences the raw pointer.
          &[]
        } else {
          // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
          // until this completion, and `want` never exceeds its length.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        self.net.write_stream(*ep_id, data).map(OpDone::Len)
      }
      OpData::SendVec { ep_id, slice_li } => {
        // SAFETY: the op keeps every vector element alive and non-overlapping
        // until this completion.
        let src_li = unsafe { view_li(slice_li) };
        self
          .net
          .write_stream_vec(*ep_id, &src_li, want)
          .map(OpDone::Len)
      }
      OpData::Shutdown { ep_id, how } => {
        let reclaimed = self.net.shutdown(*ep_id, *how)?;
        if reclaimed > 0 {
          self.ext_stat.active_pass_handle_cnt = self
            .ext_stat
            .active_pass_handle_cnt
            .saturating_sub(reclaimed);
        }
        Ok(OpDone::Unit)
      }
      OpData::UdpRecvConnected { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          // A zero-length receive never dereferences the raw pointer.
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses the whole capacity of a writable buffer
          // kept alive until this completion, and `want` never exceeds it.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        let meta = self.net.udp_recv_connected(*ep_id, dst)?;
        Ok(OpDone::RecvFrom(meta))
      }
      OpData::UdpRecv { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          // A zero-length receive never dereferences the raw pointer.
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses the whole capacity of a writable buffer
          // kept alive until this completion, and `want` never exceeds it.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        let meta = self.net.udp_recv(*ep_id, dst)?;
        Ok(OpDone::RecvFrom(meta))
      }
      OpData::UdpRecvBatch { ep_id, slice_li } => {
        // SAFETY: the op keeps every datagram slot alive and non-overlapping
        // until this completion.
        let mut view_li = unsafe { view_mut_li(slice_li) };
        let meta_li = self.net.udp_recv_batch(*ep_id, &mut view_li)?;
        Ok(OpDone::Batch(meta_li))
      }
      OpData::UdpSend { ep_id, addr } => {
        let data: &[u8] = if want == 0 {
          // A zero-length send never dereferences the raw pointer.
          &[]
        } else {
          // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
          // until this completion, and `want` never exceeds its length.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        self.net.udp_send(*ep_id, data, *addr, 0).map(OpDone::Len)
      }
      OpData::UdpSendBatch {
        ep_id,
        slice_li,
        addr_li,
      } => {
        // SAFETY: the op keeps every datagram payload alive and non-overlapping
        // until this completion.
        let src_li = unsafe { view_li(slice_li) };
        self
          .net
          .udp_send_batch(*ep_id, &src_li, addr_li)
          .map(OpDone::Len)
      }
      OpData::UdpSendGso {
        ep_id,
        addr,
        seg_size,
      } => {
        // SAFETY: `op.ptr` came from `IoBuf::into_raw` on a buffer kept alive
        // until this completion, and `want` never exceeds its length.
        let data = unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) };
        self
          .net
          .udp_send_gso(*ep_id, data, *addr, *seg_size)
          .map(OpDone::Len)
      }
      OpData::SendFile {
        file_id,
        ep_id,
        off,
      } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        // An empty range is a finished transfer, never a full pipe: it has no
        // byte to retry and must report zero so the caller stops advancing.
        if data.is_empty() {
          return Ok(OpDone::Len(0));
        }
        let n = self.net.write_stream(*ep_id, data)?;
        Ok(OpDone::Len(n))
      }
      OpData::FileReadVec {
        file_id,
        off,
        slice_li,
      } => {
        let data = self.fs.read_range(*file_id, *off, want as u64)?;
        let mut copied = 0usize;
        for entry in slice_li {
          if copied >= data.len() {
            break;
          }
          if entry.len == 0 {
            continue;
          }
          let take = entry.len.min(data.len() - copied);
          // SAFETY: `entry` owns a writable scatter slice kept alive until completion,
          // slices do not overlap, and `take <= entry.len`.
          let dst = unsafe { slice::from_raw_parts_mut(entry.ptr, entry.len) };
          dst[..take].copy_from_slice(&data[copied..copied + take]);
          copied += take;
        }
        Ok(OpDone::Len(copied))
      }
      OpData::FileWriteVec {
        file_id,
        off,
        slice_li,
      } => {
        // SAFETY: the op keeps every gather slice alive and non-overlapping
        // until this completion. Empty entries are harmless: `file_write_vec`
        // copies zero bytes and leaves the position untouched.
        let src_li = unsafe { view_li(slice_li) };
        self
          .fs
          .file_write_vec(*file_id, *off, &src_li, want)
          .map(OpDone::Len)
      }
      OpData::FileTryLock {
        file_id,
        off,
        len,
        exclusive,
      } => {
        let lock_pct = self.ext_cfg.lock_conflict_pct;
        let force_conflict = self.chaos.roll_pct(lock_pct);
        let locked =
          self
            .fs
            .file_try_lock_range(*file_id, *off, *len, *exclusive, force_conflict)?;
        if !locked {
          self.ext_stat.lock_conflict_cnt += 1;
        }
        Ok(OpDone::Bool(locked))
      }
      OpData::FileUnlock { file_id, off, len } => self
        .fs
        .file_unlock_range(*file_id, *off, *len)
        .map(|()| OpDone::Unit),
      OpData::ReadLink { path } => self.fs.fs_read_link(path).map(OpDone::Link),
      OpData::Symlink { src, dst } => self.fs.fs_symlink(src, dst).map(|()| OpDone::Unit),
      OpData::HardLink { src, dst } => self.fs.fs_hard_link(src, dst).map(|()| OpDone::Unit),
      OpData::SetTime {
        path,
        atime_ns,
        mtime_ns,
      } => self
        .fs
        .fs_set_time(path, *atime_ns, *mtime_ns)
        .map(|()| OpDone::Unit),
      OpData::ReadDirBulk { path } => self.fs.fs_read_dir_bulk(path).map(OpDone::BulkEntry),
      OpData::VolumeInfo { path } => {
        let _ = self.fs.fs_stat(path)?;
        Ok(OpDone::VolInfo(self.fs.volume_info()))
      }
      OpData::RecvPeek { ep_id } => {
        let dst: &mut [u8] = if want == 0 {
          &mut []
        } else {
          // SAFETY: `op.ptr` addresses writable buffer capacity kept alive until completion.
          unsafe { slice::from_raw_parts_mut(op.ptr, want) }
        };
        self.net.peek_stream(*ep_id, dst).map(OpDone::Len)
      }
      OpData::UdpRecvVec { ep_id, slice_li } => {
        // SAFETY: the op keeps every scatter slice alive and non-overlapping
        // until this completion.
        let mut view_li = unsafe { view_mut_li(slice_li) };
        let meta = self.net.udp_recv_vec(*ep_id, &mut view_li)?;
        Ok(OpDone::RecvFrom(meta))
      }
      OpData::UdpSendVec {
        ep_id,
        addr,
        slice_li,
      } => {
        let total = slice_li.iter().map(|entry| entry.len).sum();
        let mut merged = Vec::with_capacity(total);
        for entry in slice_li {
          if entry.len == 0 {
            continue;
          }
          // SAFETY: every gather slice stays alive until completion.
          let src = unsafe { slice::from_raw_parts(entry.ptr, entry.len) };
          merged.extend_from_slice(src);
        }
        self
          .net
          .udp_send(*ep_id, &merged, *addr, 0)
          .map(OpDone::Len)
      }
      OpData::UdsSendHandle { ep_id, handle_li } => {
        if self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_add(handle_li.len())
          > self.ext_cfg.handle_quota_cap
        {
          return Err(err(
            io::ErrorKind::OutOfMemory,
            "mock pass handle quota exhausted",
          ));
        }
        let data: &[u8] = if want == 0 {
          &[]
        } else {
          // SAFETY: `op.ptr` addresses `want` readable bytes kept alive until completion.
          unsafe { slice::from_raw_parts(op.ptr.cast_const(), want) }
        };
        let n = self.net.pass_send(*ep_id, data, handle_li)?;
        self.ext_stat.active_pass_handle_cnt += handle_li.len();
        Ok(OpDone::Len(n))
      }
      OpData::UdsRecvHandle { ep_id } => {
        let Some(pkt) = self.net.pass_pop(*ep_id)? else {
          return Ok(OpDone::Pass(0, Vec::new()));
        };
        self.ext_stat.active_pass_handle_cnt = self
          .ext_stat
          .active_pass_handle_cnt
          .saturating_sub(pkt.handle_li.len());
        let trunc_pct = self.ext_cfg.cmsg_trunc_pct;
        if !pkt.handle_li.is_empty() && self.chaos.roll_pct(trunc_pct) {
          self.ext_stat.cmsg_trunc_cnt += 1;
          return Err(err(
            io::ErrorKind::InvalidData,
            "simulated MSG_CTRUNC control message truncation",
          ));
        }
        let n = want.min(pkt.payload.len());
        if n > 0 {
          // SAFETY: `op.ptr` addresses writable capacity `>= n`.
          unsafe { op.ptr.copy_from_nonoverlapping(pkt.payload.as_ptr(), n) };
        }
        Ok(OpDone::Pass(n, pkt.handle_li))
      }
    }
  }

  /// Polls one slot, registering `waker` while the operation is in flight.
  ///
  /// The second item is the waker displaced by this registration: the caller
  /// must drop it after releasing its driver borrow, because a waker destructor
  /// is user code and may re-enter the driver through the same cell.
  pub(super) fn poll_out(
    &mut self,
    key: SlotKey,
    waker: &Waker,
  ) -> (Poll<SideResult>, Option<Waker>) {
    match self.slab.get_checked_mut(key) {
      Some(slot) => match slot.state() {
        SlotState::Submitted | SlotState::Waiting | SlotState::PendingNotif => {
          return (Poll::Pending, slot.register_waker(waker));
        }
        SlotState::Completed => {
          let _ = slot.take_result();
        }
        SlotState::Orphan | SlotState::OrphanNotif => return (Poll::Pending, None),
        // A future only polls its own live slot; a freed one means the mock
        // completion/cleanup state machine is broken.
        SlotState::Free => {
          unreachable!("a polled slot vanished before its future observed completion")
        }
      },
      None => unreachable!("a polled slot vanished before its future observed completion"),
    }
    if self.slab.free(key) {
      self.maybe_stale(key);
    }
    (Poll::Ready(self.take_side(key)), None)
  }

  /// Removes the payload stored for `key`.
  pub(super) fn take_side(&mut self, key: SlotKey) -> SideResult {
    self
      .side_res_map
      .remove(&key)
      .expect("completed slot without a side result")
  }

  /// Abandons the future of `key`, handing `buf` to the slot when still live.
  ///
  /// A payload the slot cannot take is handed back so its destructor runs after
  /// the driver borrow ends, because dropping a buffer may release arbitrary
  /// user state. The slot waker leaves with it for the same reason.
  pub(super) fn abandon<B: 'static>(
    &mut self,
    key: SlotKey,
    buf: B,
    wake_li: &mut Vec<Waker>,
  ) -> (Option<B>, Option<Waker>) {
    self.chaos.stat.cancel_cnt += 1;
    if let Some(pos) = self.staged_sq.iter().position(|op| op.key == key) {
      self.staged_sq.remove(pos);
      // A polled staged operation is `Waiting`, so its waker leaves with the
      // release instead of dropping under the borrow.
      let (released, displaced) = self.slab.free_take_waker(key);
      if released {
        self.maybe_stale(key);
      }
      return (Some(buf), displaced);
    }

    // A blocked operation must not sit in flight forever once its future is
    // gone; the next step completes it with `Interrupted` and releases the slot.
    if let Some(&idx) = self.op_pos_map.get(&key) {
      self.in_flight_li[idx].canceled = true;
    }
    let state = self.slab.get_checked_mut(key).map(|slot| slot.state());
    match state {
      // These states store the payload for the completion to release.
      Some(SlotState::Submitted | SlotState::Waiting | SlotState::PendingNotif) => {
        let displaced = self
          .slab
          .get_checked_mut(key)
          .and_then(|slot| slot.abandon(buf).1);
        (None, displaced)
      }
      // The operation already finished, so its slot and side result can return
      // to the free list while the payload is handed back to drop outside the
      // borrow.
      Some(SlotState::Completed | SlotState::Free) => {
        // The result owns any new handle until its future takes delivery.
        match self.side_res_map.remove(&key) {
          Some(Ok(OpDone::File(id))) => {
            self.fs.file_close(id).expect("unclaimed file is open");
          }
          Some(Ok(OpDone::Accept(id, _))) => {
            self.close_ep(id);
            *wake_li = self.take_read_waker_li();
          }
          _ => {}
        }
        let (released, displaced) = self.slab.free_take_waker(key);
        if released {
          self.maybe_stale(key);
        }
        (Some(buf), displaced)
      }
      // A slot owned by another orphan keeps its own payload; the local token
      // is handed back and the slot is left untouched.
      Some(SlotState::Orphan | SlotState::OrphanNotif) => (Some(buf), None),
      // A vanished slot owns no completion, so any side result it left is
      // released here.
      None => {
        self.side_res_map.remove(&key);
        (Some(buf), None)
      }
    }
  }

  /// Schedules a late completion for a recycled generation.
  pub(super) fn maybe_stale(&mut self, key: SlotKey) {
    let pct = self.chaos.cfg.stale_cqe_pct;
    if !self.chaos.roll_pct(pct) {
      return;
    }
    let due_ns = self.clock.now_ns().saturating_add(self.chaos.stale_delay());
    self.stale_li.push(PendingStale { key, due_ns });
    self.chaos.stat.stale_cqe_injected_cnt += 1;
  }
}
