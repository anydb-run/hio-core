//! Lane-table tests for [`MpmcShardSeg`](crate::MpmcShardSeg).
//!
//! The shared bodies live in `seg_shard_common`; MPMC keeps its hot-lane hint at
//! the default so the scan starts from lane zero.

use crate::seg_shard::seg_shard_common::shard_lane_tests;

shard_lane_tests!(crate::MpmcShardSeg<u64>);
