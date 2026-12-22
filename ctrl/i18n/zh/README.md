# hio_ctrl

单核异步控制原语：指数退避、滑动窗口限流、单飞合并、截止时间检查，以及让一个 future 同时与中止信号、截止时间竞速。

全部面向 `!Send` 的线程即核运行时，不使用原子操作，也没有跨核同步开销。

## 竞速

`Guarded` 把一个 future 与可选的 `AbortToken`、可选截止时间放进同一个状态机。每次唤醒只轮询一次内部 future，它保持挂起时才依次查看中止信号和定时器，因此不需要克隆或装箱内部 future。

- `Guarded::new`：截止时间到期时返回 `GuardedOut::Expired(())`。
- `Guarded::tagged`：截止时间携带一个标签，到期时原样返回，用来区分语句、事务等不同种类的截止时间。
- 内部 future 先完成时返回 `GuardedOut::Done`，中止信号先触发时返回 `GuardedOut::Aborted`。
- 已中止的令牌或已过去的截止时间在首次轮询时报告，此前内部 future 已被轮询一次。
- 两个信号都不提供时，竞速等价于内部 future 本身。

```rust
use core::future::pending;
use std::time::{Duration, Instant};

use hio_ctrl::{Guarded, GuardedOut};
use hio_sync::AbortSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
  Statement,
  Transaction,
}

let src = AbortSource::new();
let token = src.token();

// 就绪的 future 胜过两个信号。
let deadline = Instant::now() + Duration::from_secs(10);
let out = Guarded::tagged(async { 7 }, Some(&token), Some((deadline, Kind::Statement))).await;
assert_eq!(out, GuardedOut::Done(7));

// 已过去的截止时间报告它携带的标签。
let elapsed = Instant::now() - Duration::from_millis(1);
let out = Guarded::tagged(pending(), Some(&token), Some((elapsed, Kind::Transaction))).await;
assert_eq!(out, GuardedOut::Expired(Kind::Transaction));
```

## 指数退避

`ExpBackoff` 定义退避策略：延迟上限从 `base_us` 起每次尝试翻倍，封顶 `cap_us`，实际延迟在上限内均匀随机抽取。

- `ExpBackoff::new`：指定基准、上限与最大位移位数；`ExpBackoff::cas` 是比较并交换重试的默认策略。
- `BackoffState`：带尝试计数的退避序列，`next_delay` 取出当前延迟并推进计数，`reset` 回到第零次。
- `AbortableBackoff`：把每次等待绑定到可选截止时间和 `AbortToken`，等待中中止返回 `BackoffErr::Aborted`，超时返回 `BackoffErr::TimedOut`。
- `cas_backoff_dur`、`cas_backoff_wait`：按尝试次数取出有界的抖动延迟，并在可选截止时间内等待。

## 滑动窗口限流

`WindowRateLimiter` 按键记录事件时间戳，时间由调用方传入，适合按租户或按连接限制速率。

- `new`：一个窗口内最多接受的次数与窗口宽度。
- `allow`、`allow_ref`：记录一次事件并报告是否放行，后者只在首次见到该键时克隆。
- `count`：键在当前窗口内的事件数。
- `prune`、`remove`、`clear`：清理过期时间戳或整条记录。

## 单飞合并

`SingleFlight` 让同一个键只由一个调用方执行加载，其余调用方等待结果。

- `enter`：登记自己为牵头方；已有牵头方时返回 `None`。
- `is_leader`：某个键当前是否有牵头方。
- `FlightLead`：牵头凭证，析构时让出键。

## 截止时间检查

`DeadlineCheck` 保存可选的单调截止时间，供重试循环和定时器共用。

- `is_expired`、`check`：截止时间是否已经到达，`check` 到达时返回 `DeadlineElapsed`。
- `remaining`、`remaining_ms`：剩余时间，下限为零。
- `clamp_delay`：把延迟截断到截止时间，并报告是否发生截断。
- `min`、`min_deadline`、`earliest_of`：取多个截止时间中最早的一个。
