//! 有界环、单槽交接与分段队列的最小用法。
//!
//! 三者都实现 `RawQueue`，所以同一个 `drain` 泛型函数可以驱动任意一种队列；
//! 只有 `RawSelectQueue` 的实现才需要选择器的两阶段取数。

use hio_queue::{OneSpsc, RawQueue, SpscRing, SpscSeg};

/// 依次取出队首所有元素，返回取到的个数。
fn drain<Q: RawQueue<Item = u32>>(q: &Q) -> usize {
  let mut cnt = 0;
  // SAFETY: the example is the only consumer of this queue.
  while unsafe { q.try_pop() }.is_some() {
    cnt += 1;
  }
  cnt
}

fn main() {
  // 有界环：容量由 `new` 指定，满了就返回原值。
  let ring = SpscRing::new(4);
  // SAFETY: the example is the only producer of this ring.
  unsafe { ring.try_push(1) }.unwrap();
  // SAFETY: the example is the only producer of this ring.
  unsafe { ring.try_push(2) }.unwrap();
  assert_eq!(drain(&ring), 2);

  // 单槽交接：逻辑容量固定为 1，状态与槽内联。
  let one = OneSpsc::new();
  // SAFETY: the example is the only producer of this slot.
  unsafe { one.try_push(3) }.unwrap();
  // SAFETY: the example is the only consumer of this slot.
  assert_eq!(unsafe { one.try_pop() }, Some(3));

  // 分段队列：容量无上限，`push` 不返回失败。
  let seg = SpscSeg::new();
  for val in [4, 5, 6] {
    // SAFETY: the example is the sole producer of this segment queue.
    unsafe { seg.push(val) };
  }
  assert_eq!(drain(&seg), 3);
}
