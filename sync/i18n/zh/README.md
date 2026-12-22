# hio_sync

hio 的单核同步原语，覆盖互斥锁、读写锁、信号量、通知、关闭闸门、取消广播、状态广播（`Watch`）与多生产者单消费者通道。

运行时每个操作系统线程独占一个执行核心，原语从不跨线程共享，因此全部状态由普通单元格承担，热路径没有原子指令。互斥锁、读写锁、信号量、通知与多生产者通道的等待者把节点放在调用方栈上挂入侵入式链表，挂起、唤醒与取消都不分配内存。释放资源时直接把所有权交给队首，既不惊群，也不丢唤醒。

## 性能评测

${ ./bench.md }

## 核心特点

- 取消安全：`select` 或超时丢弃等待 Future 时精确摘链；已拿到所有权的等待者会交还资源并继续唤醒后续等待者。
- 写者优先：读写锁的队列一旦非空，新读者不再插队，避免持续的读者流饿死写者。
- 部分填充：信号量的一次释放可以先满足队首等待者的部分请求，余下许可留给下一轮，顺序与许可都不会丢。
- 状态广播：`watch` 提供单核零分配最新值广播，生产者原地覆盖状态并递增版本号，消费者通过侵入式链表订阅更新而跳过中间状态。

## 特性门控

- `std`（默认）：仅透传 `hio_slab/std`；原语本身始终以 `#![no_std]` + `alloc` 编译。
- `hio_exec`：引入 `hio_exec`，提供 `acquire_timeout`、`acquire_pair_timeout`、`acquire_pair_timeout_owned` 与 `AcquireTimeoutError`。

## 文件布局

- `src/lib.rs`：包级概述与公开导出。
- `src/waiter.rs`：共享等待节点与批量授权。
- `src/error.rs`：加锁、许可与通道的错误类型。
- `src/mutex.rs`：互斥锁、互斥守卫与等待 Future。
- `src/rwlock.rs`：读写锁、读守卫、写守卫与等待 Future。
- `src/sem.rs`：计数信号量、许可租约与等待 Future。
- `src/notify.rs`：单次与广播通知。
- `src/gate.rs`：关闭闸门、进行中计数与排空等待。
- `src/abort.rs`：取消广播、`AbortGuard` 析构中止守卫、可克隆令牌与监听 Future。
- `src/mpsc.rs`：有界多生产者单消费者通道。
- `src/watch.rs`：单核最新值广播通道（`Watch`）。
- `examples/sync_core.rs`：在单核上下文上运行核心原语的演示。

## 使用与接口

```rust
//! 在单个核上下文上运行协作任务，演示互斥锁、读写锁、信号量、通知
//! 与多生产者通道。

use std::{cell::Cell, rc::Rc};

use hio_exec::{CoreContext, spawn_local, yield_now};
use hio_sync::{Mutex, Notify, RwLock, Semaphore, mpsc};

fn main() {
  let ctx = CoreContext::new();
  let _guard = ctx.enter();

  // 互斥锁：四个任务跨让出持锁并各加一。
  let counter = Rc::new(Mutex::new(0_u32));
  for _ in 0..4 {
    let counter = Rc::clone(&counter);
    spawn_local(async move {
      let mut val = counter.lock().await;
      let seen = *val;
      // 守卫保持持有，因此下一个任务能看到更新后的值。
      yield_now().await;
      *val = seen + 1;
    })
    .detach();
  }

  // 读写锁：三个读者共享租约，写者等待最后一个读者结束。
  let rw = Rc::new(RwLock::new(5_u32));
  let live_reader = Rc::new(Cell::new(0_u32));
  let peak_reader = Rc::new(Cell::new(0_u32));
  let read_sum = Rc::new(Cell::new(0_u32));
  for _ in 0..3 {
    let rw = Rc::clone(&rw);
    let live = Rc::clone(&live_reader);
    let peak = Rc::clone(&peak_reader);
    let sum = Rc::clone(&read_sum);
    spawn_local(async move {
      let read = rw.read().await;
      live.set(live.get() + 1);
      peak.set(peak.get().max(live.get()));
      yield_now().await;
      sum.set(sum.get() + *read);
      live.set(live.get() - 1);
    })
    .detach();
  }
  {
    let rw = Rc::clone(&rw);
    spawn_local(async move {
      let mut write = rw.write().await;
      *write += 10;
      yield_now().await;
      *write += 1;
    })
    .detach();
  }

  // 信号量：批量请求先被部分满足，随后被完全满足。
  let sem = Rc::new(Semaphore::new(0));
  let sem_held = Rc::new(Cell::new(0_usize));
  let sem_left = Rc::new(Cell::new(0_usize));
  {
    let sem = Rc::clone(&sem);
    let held = Rc::clone(&sem_held);
    let left = Rc::clone(&sem_left);
    spawn_local(async move {
      let mut permit = sem.acquire(3).await.expect("the semaphore stays open");
      held.set(permit.cnt());
      let one = permit
        .split(1)
        .expect("the lease holds at least one permit");
      // 拆分出的租约一经丢弃即归还其许可。
      drop(one);
      held.set(permit.cnt());
      drop(permit);
      left.set(sem.available_permit());
    })
    .detach();
  }
  {
    let sem = Rc::clone(&sem);
    spawn_local(async move {
      yield_now().await;
      // 两个许可只填满排队请求的一部分。
      sem.add_permit(2);
      yield_now().await;
      // 再加两个补满请求，并余下一个。
      sem.add_permit(2);
    })
    .detach();
  }

  // 通知：一个预存的一次性许可加一次广播，唤醒每个等待者。
  let notify = Rc::new(Notify::new());
  let notify_cnt = Rc::new(Cell::new(0_u32));
  notify.notify_one();
  for _ in 0..3 {
    let notify = Rc::clone(&notify);
    let cnt = Rc::clone(&notify_cnt);
    spawn_local(async move {
      notify.notified().await;
      cnt.set(cnt.get() + 1);
    })
    .detach();
  }
  {
    let notify = Rc::clone(&notify);
    spawn_local(async move {
      yield_now().await;
      notify.notify_waiter_li();
    })
    .detach();
  }

  // 多生产者通道：两个发送者在只有两个槽位的通道上阻塞，
  // 一个接收者按批取出。
  let (tx, mut rx) = mpsc::channel::<u32>(2);
  let recv_cnt = Rc::new(Cell::new(0_usize));
  let batch_cnt = Rc::new(Cell::new(0_usize));
  let mpsc_cap = Rc::new(Cell::new(0_usize));
  {
    let tx = tx.clone();
    spawn_local(async move {
      for val in 0..4 {
        tx.send(val).await.expect("the receiver stays open");
      }
    })
    .detach();
  }
  spawn_local(async move {
    for val in 4..8 {
      tx.send(val).await.expect("the receiver stays open");
    }
  })
  .detach();
  {
    let cnt = Rc::clone(&recv_cnt);
    let batch_n = Rc::clone(&batch_cnt);
    let cap = Rc::clone(&mpsc_cap);
    spawn_local(async move {
      let mut out = Vec::new();
      loop {
        let n = rx.recv_many(&mut out, 3).await;
        if n == 0 {
          break;
        }
        batch_n.set(batch_n.get() + 1);
      }
      cnt.set(out.len());
      cap.set(rx.max_capacity());
    })
    .detach();
  }

  ctx.drive_until_idle();

  println!(
    "sync: mutex {}, read sum {}, reader peak {}, rw {}, sem held {}, sem left {}, notify {}, mpsc {} in {} batch, mpsc cap {}",
    *counter.try_lock().expect("the mutex is free"),
    read_sum.get(),
    peak_reader.get(),
    *rw.try_read().expect("the rwlock is free"),
    sem_held.get(),
    sem_left.get(),
    notify_cnt.get(),
    recv_cnt.get(),
    batch_cnt.get(),
    mpsc_cap.get(),
  );
}
```

演示在确定性单核上运行，输出为 `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, mpsc 8 in 4 batch, mpsc cap 2`。

## 接口

### 互斥锁

`Mutex<T>` 提供 `new`、`try_lock`、`lock`、`is_locked`、`get_mut` 与 `into_inner`。`lock` 返回 `MutexLockFut`，等待者按 FIFO 排队；`MutexGuard` 实现 `Deref` 与 `DerefMut`，析构时把锁交给队首。`Mutex` 还实现 `Default`、`From<T>` 与 `Debug`。

### 读写锁

`RwLock<T>` 提供 `new`、`try_read`、`try_write`、`read`、`write`、`get_mut` 与 `into_inner`。`RwLockReadFut` 与 `RwLockWriteFut` 分别产出 `RwLockReadGuard` 与 `RwLockWriteGuard`。队列非空时新读者不再插队，释放写锁时一次放行队首连续的读者。

### 信号量

`Semaphore::new(permit)` 创建信号量，`MAX_PERMIT` 是单次请求与许可总数的上限。`acquire(n)` 返回 `AcquireFut`，等待者按 FIFO 获取，队首可先得到部分许可；`try_acquire(n)` 立即返回 `SemaphorePermit` 或 `TryAcquireError`，已有等待者排队时拒绝插队。

`add_permit`、`forget_permit`、`available_permit`、`limit`、`update_limit`、`is_closed` 与 `close` 管理许可数量、上限与关闭状态。`SemaphorePermit` 提供 `cnt`、`forget`、`split` 与 `merge`，析构时自动归还许可；`OwnedSemaphorePermit` 自带 `Rc<Semaphore>`，可跨 `.await` 移动。

配对获取避免持有一把锁等待另一把：`try_acquire_pair(a, na, b, nb)` 原子尝试两把信号量，任一失败立即退还；`acquire_pair` 先取 `a`，在 `b` 上仅做一次尝试，失败就归还 `a` 再于 `b` 排队，因此不会死锁。`Semaphore` 上另有同名方法，以及接受 `Rc<Self>` 的 `try_acquire_pair_owned`。

启用 `hio_exec` 特性后另有 `acquire_timeout(n, dur)`、`acquire_pair_timeout` 与 `acquire_pair_timeout_owned`；超时或取消都退还已取得的许可，错误为 `AcquireTimeoutError`。

### 通知

`Notify` 提供 `new`、`notified`、`notify_one` 与 `notify_waiter_li`。`notify_one` 唤醒队首等待者，没有等待者时存下一次许可；`notify_waiter_li` 广播唤醒调用时已排队的等待者。`Notified` 实现 `Future<Output = ()>`，`enable` 可以在不提供唤醒器的情况下预先登记。

### 多生产者单消费者通道

`mpsc::channel::<T>(cap)` 返回可克隆的 `Sender<T>` 与唯一的 `Receiver<T>`，`cap` 必须大于零。

`Sender` 提供 `send`、`try_send`、`is_closed`、`len`、`is_empty`、`capacity` 与 `max_capacity`。缓冲区在首次发送时才分配，按需增长到 `cap`；槽位耗尽时 `send` 返回 `SendFut`，把发送者按 FIFO 挂起。

`Receiver` 提供 `recv`、`recv_many`、`try_recv`、`close`、`is_closed`、`len`、`is_empty`、`capacity` 与 `max_capacity`。`recv` 返回 `RecvFut`，产出 `Option<T>`；`recv_many(out, limit)` 返回 `RecvManyFut`，一次搬运至多 `limit` 个值并返回数量；返回 `0` 表示通道已关闭且排空，或 `limit` 本身为零。`close` 停止接收新值，并以 `SendError` 唤醒被阻塞的发送者。

### 状态广播

`watch::channel(init)` 创建共享同一 `Watch` 的 `(WatchTx<T>, WatchRx<T>)`，初始版本号为 `0` 且对返回的接收端默认视为已读。

- `Watch<T>`：可直接内嵌而无需 `Rc`；提供 `new`、`version`、`is_closed`、`borrow`、`send`、`send_replace`、`send_modify`、`send_if_modified`、`close` 与 `changed`，并实现 `Default` 与 `Debug`。
- `WatchTx<T>`：可克隆的发送端，提供 `send`、`send_replace`、`send_modify`、`send_if_modified`、`borrow`、`subscribe`、`is_closed` 与 `close`；最后一个发送端析构时自动关闭通道。
- `WatchRx<T>`：可克隆的订阅端，跟踪各自已读版本号；提供 `borrow`、`borrow_and_update`、`has_changed`、`mark_unchanged`、`mark_changed`、`changed` 与 `wait_until`。
- `WatchRef<'a, T>`：实现 `Deref<Target = T>` 的共享借用守卫，提供 `version` 与 `has_changed`。
- `WatchChangedFut<'a, T>`：由 `Watch::changed` 与 `WatchRx::changed` 返回的零分配 `!Unpin` Future，完成时返回 `Result<(), WatchClosed>`。

### 关闭闸门

`Gate::enter` 在闸门仍开启时返回 `GateGuard`，并把进行中计数加一；`enter_owned` 以 `Rc<Gate>` 返回不借用的 `GateGuardOwned`，可移入任务。`close` 立即关闭闸门，返回的 `GateCloseFut` 等全部守卫析构后完成。`active_cnt`、`is_closed` 与 `close` 用于停机排空；已关闭的闸门拒绝新进入，返回 `GateClosed`。

### 取消广播

`AbortSource::abort` 立刻置位并唤醒全部监听者，`token` 返回可克隆的 `AbortToken`。`AbortSource` 与 `AbortToken` 都提供 `is_aborted`、`check` 与 `aborted`：`check` 在已取消时返回 `AbortedError`，`aborted` 返回 `AbortFut`。监听者把节点放在栈上挂入等待链，取消或丢弃都不分配内存。

### 错误

`TryLockError::WouldBlock` 表示非阻塞加锁失败，互斥锁与读写锁共用。`TryAcquireError` 区分 `Closed` 与 `NoPermit`，`ClosedError` 表示信号量已关闭；`GateClosed` 表示闸门已关闭，`WatchClosed` 表示状态广播通道已关闭且无未读版本，`AbortedError` 表示取消已置位。

`TryRecvError` 区分 `Empty` 与 `Closed`。`SendError<T>` 与 `TrySendError<T>` 保留未能发送的值，后者区分 `Full` 与 `Closed`，并提供 `into_inner`。

固定消息的错误由内部 `fixed_error!` 宏实现 `Display` 与 `Error`，不分配也不携带文本；启用 `hio_exec` 后 `AcquireTimeoutError` 区分 `Closed` 与 `TimedOut`。

## 性能评测明细

${ ./bench/detail.md }
