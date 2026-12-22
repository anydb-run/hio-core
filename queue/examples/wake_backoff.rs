//! 三态唤醒标志与退避预算的用法。
//!
//! `AwakeFlag` 把「目标已醒」「唤醒在途」「已通知」区分开，`mark_notified`
//! 的返回值就是发送方是否需要发起系统调用；`Backoff` 给出自旋到让出的推进序列。

use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

fn main() {
  let flag = AwakeFlag::new();
  // 目标是清醒的：调用方无需系统调用。
  assert!(flag.mark_notified());

  // 目标循环入睡前发布 IDLE，并得知是否有与之竞争的唤醒。
  let raced = flag.reset_to_idle();
  assert!(raced);

  // 目标被唤醒后清除待处理通知。
  flag.set_awake();

  // 两级预算：`spin` 只消耗自旋阶段，跨过自旋上限后由 `snooze` 继续推进到让出阶段。
  let mut backoff = Backoff::with_cfg(BackoffCfg::new(2, 2));
  backoff.spin();
  backoff.spin();
  assert!(!backoff.is_done());
  backoff.snooze();
  assert!(backoff.is_done());
  // 预算耗尽后继续调用只让出线程，不再推进步数，调用方循环不会卡死。
  backoff.snooze();
  assert!(backoff.is_done());
}
