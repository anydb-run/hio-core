// WFQ group accounting: per-poll virtual-time charge and equal-share rotation.

use super::*;
use crate::sched::DEFAULT_PREEMPT_SLICE_NS;

/// A slice large enough that the default-share scaling maps it one-to-one to
/// virtual nanoseconds, which keeps the expected value readable.
const SLICE_NS: u64 = 500_000;

/// Virtual-time quantum each poll is charged in the rotation test.
const FIXED_DT_NS: u64 = 1_000;

/// Selections per group; four groups rotate over `MAX_SCHED_GROUP * ROUNDS`.
const ROUNDS: usize = 8;

#[test]
fn charge_clamps_wall_clock_delta_to_slice() {
  let mut tbl = SchedGroupTable::new();
  // A 10 ms wall-clock gap is what an OS preemption injects between two
  // polls; only one slice of it may reach the group's virtual runtime.
  tbl.charge(1, 10_000_000, SLICE_NS, 0b0010);
  assert_eq!(tbl.vruntime_li[1], SLICE_NS);
}

#[test]
fn charge_zero_slice_uses_default_cap() {
  let mut tbl = SchedGroupTable::new();
  tbl.charge(1, 10_000_000, 0, 0b0010);
  assert_eq!(tbl.vruntime_li[1], DEFAULT_PREEMPT_SLICE_NS);
}

#[test]
fn charge_zero_slice_keeps_share_ratio() {
  let g1 = SchedGroup::from_raw(1).expect("group 1 is valid");
  // A zero slice only changes the preemption cadence, so the share ratio must
  // hold exactly as it does under the default slice.
  for slice_ns in [0, DEFAULT_PREEMPT_SLICE_NS] {
    let mut tbl = SchedGroupTable::new();
    tbl.set_share(g1, NonZeroU32::new(2000).expect("share is non-zero"));
    tbl.charge(1, 1_000, slice_ns, 0b0110);
    tbl.charge(2, 1_000, slice_ns, 0b0110);
    assert_eq!(tbl.vruntime_li[2], 1_000);
    assert_eq!(tbl.vruntime_li[1], 500);
  }
}

#[test]
fn equal_share_wfq_rotates_every_group_evenly() {
  let mut tbl = SchedGroupTable::new();
  // Groups 1..3 are the active extra groups; group 0 joins through
  // `group0_active`, so all four rotate.
  tbl.non_default_mask = 0b1110;
  let mut picked_li = [0_u64; 4];
  for _ in 0..(4 * ROUNDS) {
    let gid = tbl.pick_wfq(true).expect("group 0 is always active");
    picked_li[gid] += 1;
    // Equal shares and an identical charge per pick keep every group's
    // virtual runtime level, so the minimum is always the next in rotation.
    tbl.charge(gid, FIXED_DT_NS, FIXED_DT_NS, 0b1111);
  }
  for (gid, &cnt) in picked_li.iter().enumerate() {
    assert_eq!(
      cnt, ROUNDS as u64,
      "group {gid} must be picked exactly {ROUNDS} times"
    );
  }
}

#[test]
fn charge_only_debits_the_charged_group_below_threshold() {
  let mut tbl = SchedGroupTable::new();
  // Every active group sits far below the rebase threshold, so the charged
  // group's own virtual time already proves no rebase is due: nothing but that
  // group may move, exactly as the skipped scan would have decided.
  tbl.vruntime_li = [4, 7, 11, 13, 0, 0, 0, 0];
  tbl.charge(1, FIXED_DT_NS, FIXED_DT_NS, 0b1111);
  assert_eq!(tbl.vruntime_li, [4, 7 + FIXED_DT_NS, 11, 13, 0, 0, 0, 0]);
}

#[test]
fn charge_keeps_rebase_semantics_in_two_steps() {
  let mut tbl = SchedGroupTable::new();
  // Step one: the charge lifts group 1 past the threshold while the least
  // charged active group (group 0) stays below it. A rebase needs *every*
  // active group above the threshold, so nothing may be subtracted and each
  // group keeps its value plus its own charge.
  tbl.vruntime_li = [3, REBASE_THRESHOLD - 500, 5, 0, 0, 0, 0, 0];
  tbl.charge(1, FIXED_DT_NS, FIXED_DT_NS, 0b0111);
  assert_eq!(
    tbl.vruntime_li,
    [3, REBASE_THRESHOLD + 500, 5, 0, 0, 0, 0, 0]
  );

  // Step two: four equal-share groups all clear the threshold with known
  // gaps. Charging the furthest-advanced group leaves the group-0 minimum
  // above the threshold, so the whole table shifts down by that same minimum
  // and every pairwise debt, hence the strict `pick_wfq` order, survives.
  let mut tbl = SchedGroupTable::new();
  let base = REBASE_THRESHOLD + 100;
  tbl.vruntime_li = [base, base + 100, base + 200, base + 800, 0, 0, 0, 0];
  tbl.charge(3, FIXED_DT_NS, FIXED_DT_NS, 0b1111);
  assert_eq!(
    tbl.vruntime_li,
    [0, 100, 200, 800 + FIXED_DT_NS, 0, 0, 0, 0]
  );
  assert!(
    tbl.vruntime_li[..4].windows(2).all(|w| w[0] < w[1]),
    "rebase must keep the strict group order that `pick_wfq` walks"
  );
}

#[test]
fn charge_rebases_even_when_the_charged_group_drained() {
  let mut tbl = SchedGroupTable::new();
  // Group 1 emptied its queue, so `active_mask` no longer names it even though
  // its virtual time is far ahead; the scan must still run against the
  // remaining minimum instead of trusting the charged group.
  tbl.vruntime_li = [REBASE_THRESHOLD + 9, REBASE_THRESHOLD + 5, 0, 0, 0, 0, 0, 0];
  tbl.charge(1, FIXED_DT_NS, FIXED_DT_NS, 0b0001);
  // Group 1 keeps its 4 ns advance over group 0 plus one full charge.
  assert_eq!(tbl.vruntime_li, [0, 996, 0, 0, 0, 0, 0, 0]);
}
