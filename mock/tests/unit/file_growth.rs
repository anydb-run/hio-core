//! Private unit tests of inode growth: append writes and truncation must
//! reserve amortized capacity instead of reallocating on every request.
//!
//! Included by `src/fs/file.rs` through `#[cfg(test)] #[path = ...]`, so the
//! tests stay a child module of `fs::file` and can inspect crate-private state.

use std::path::Path;

use hio_trait::OpenOpt;

use crate::fs::MockFs;

/// Number of one-byte growth steps each path performs.
const STEPS: usize = 4096;
/// Amortized growth changes capacity a logarithmic number of times; exact
/// per-request reservation changes it on every step.
const MAX_CAP_CHANGES: usize = 16;

fn open_append(fs: &mut MockFs, path: &str) -> u64 {
  let opt = OpenOpt {
    write: true,
    create: true,
    append: true,
    ..OpenOpt::new()
  };
  fs.file_open(Path::new(path), opt).expect("open")
}

fn inode_of(fs: &MockFs, file: u64) -> u64 {
  fs.handle(file).expect("handle").ino
}

fn cap_of(fs: &MockFs, ino: u64) -> usize {
  fs.inode_map.get(&ino).expect("inode").data.capacity()
}

/// Runs `step` `STEPS` times and reports how often inode capacity changed.
fn cap_changes(fs: &mut MockFs, file: u64, mut step: impl FnMut(&mut MockFs)) -> usize {
  let ino = inode_of(fs, file);
  let mut cap = cap_of(fs, ino);
  let mut changes = 0;
  for _ in 0..STEPS {
    step(fs);
    let next = cap_of(fs, ino);
    if next != cap {
      changes += 1;
      cap = next;
    }
  }
  changes
}

#[test]
fn append_growth_is_amortized() {
  let mut fs = MockFs::new();
  let file = open_append(&mut fs, "/append");
  let changes = cap_changes(&mut fs, file, |fs| {
    fs.file_write_at(file, 0, &[1]).expect("write");
  });
  assert!(
    changes <= MAX_CAP_CHANGES,
    "capacity changed {changes} times"
  );
  let data = &fs.inode_map.get(&inode_of(&fs, file)).expect("inode").data;
  assert_eq!(data.len(), STEPS);
  assert!(data.iter().all(|&byte| byte == 1));
}

#[test]
fn vector_append_growth_is_amortized() {
  let mut fs = MockFs::new();
  let file = open_append(&mut fs, "/vector");
  let changes = cap_changes(&mut fs, file, |fs| {
    fs.file_write_vec(file, 0, &[&[2]], 1).expect("write");
  });
  assert!(
    changes <= MAX_CAP_CHANGES,
    "capacity changed {changes} times"
  );
  let data = &fs.inode_map.get(&inode_of(&fs, file)).expect("inode").data;
  assert_eq!(data.len(), STEPS);
  assert!(data.iter().all(|&byte| byte == 2));
}

#[test]
fn set_len_growth_is_amortized() {
  let mut fs = MockFs::new();
  let file = open_append(&mut fs, "/set_len");
  let mut len = 0;
  let changes = cap_changes(&mut fs, file, |fs| {
    len += 1;
    fs.file_set_len(file, len).expect("set_len");
  });
  assert!(
    changes <= MAX_CAP_CHANGES,
    "capacity changed {changes} times"
  );
  let data = &fs.inode_map.get(&inode_of(&fs, file)).expect("inode").data;
  assert_eq!(data.len(), STEPS);
  assert!(data.iter().all(|&byte| byte == 0));
}
