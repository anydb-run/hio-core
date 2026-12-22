[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio 的單核同步原語，覆蓋互斥鎖、讀寫鎖、訊號量、通知與兩類通道。

執行時每個作業系統執行緒獨佔一個執行核心，原語從不跨執行緒共用，因此全部狀態由一般儲存格承擔，熱路徑沒有原子指令。互斥鎖、讀寫鎖、訊號量、通知與多生產者通道的等待者把節點放在呼叫方棧上掛入侵入式鏈表，掛起、喚醒與取消都不配置記憶體；單值通道只為一個共用狀態配置 `Rc`。釋放資源時直接把所有權交給隊首，既不驚群，也不丟喚醒。

## 設計要點

- 取消安全：`select` 或逾時丟棄等待 Future 時精確摘鏈；已拿到所有權的等待者會交還資源並繼續喚起後續等待者。
- 寫者优先：讀寫鎖的佇列一旦非空，新讀者不再插隊，避免持續的讀者流餓死寫者。
- 部分填充：訊號量的一次釋放可以先滿足隊首等待者的部分請求，餘下許可留給下一輪，順序與許可都不會丟。
- 延遲緩衝：多生產者單消費者通道首次發送才配置，增長到請求容量為止，長期低佔用後自動收縮。

## 檔案佈局

| 檔案                    | 內容                                      |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | 套件層概述、公開匯出與共用等待節點。      |
| `src/error.rs`          | 加鎖、許可與通道的錯誤類型。              |
| `src/mutex.rs`          | 互斥鎖、互斥守衛與等待 Future。           |
| `src/rwlock.rs`         | 讀寫鎖、讀守衛、寫守衛與兩個等待 Future。 |
| `src/sem.rs`            | 計數訊號量、許可租約與等待 Future。       |
| `src/notify.rs`         | 單次與廣播通知。                          |
| `src/oneshot.rs`        | 單值通道。                                |
| `src/mpsc.rs`           | 有界多生產者單消費者通道。                |
| `examples/sync_core.rs` | 在單核上下文中執行全部六種原語的示範。    |

## 使用與介面

```rust
//! Runs cooperative tasks on one core context and exercises every primitive:
//! mutex, reader/writer lock, semaphore, notify, one-shot and mpsc.

use std::{cell::Cell, rc::Rc};

use hio_exec::{CoreContext, spawn_local, yield_now};
use hio_sync::{Mutex, Notify, RwLock, Semaphore, mpsc, oneshot};

fn main() {
  let ctx = CoreContext::new();
  let _guard = ctx.enter();

  // Mutex: four tasks add one while holding the lock across a yield.
  let counter = Rc::new(Mutex::new(0_u32));
  for _ in 0..4 {
    let counter = Rc::clone(&counter);
    spawn_local(async move {
      let mut val = counter.lock().await;
      let seen = *val;
      // The guard stays held, so the next task observes the updated value.
      yield_now().await;
      *val = seen + 1;
    })
    .detach();
  }

  // RwLock: three readers share a lease while a writer waits for the last one.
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

  // Semaphore: a batch request is filled partially, then completely.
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
      // The split lease returns its permit as soon as it drops.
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
      // Two permits only fill part of the queued request.
      sem.add_permit(2);
      yield_now().await;
      // Two more complete it and leave one spare.
      sem.add_permit(2);
    })
    .detach();
  }

  // Notify: a stored one-shot permit plus one broadcast wake every waiter.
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

  // Oneshot: a request and a reply travel over two single-value channels.
  let (req_tx, req_rx) = oneshot::channel::<u32>();
  let (rsp_tx, rsp_rx) = oneshot::channel::<u32>();
  let answer = Rc::new(Cell::new(0_u32));
  {
    let answer = Rc::clone(&answer);
    spawn_local(async move {
      req_tx.send(21).expect("the worker is waiting");
      answer.set(rsp_rx.await.expect("the worker replies"));
    })
    .detach();
  }
  spawn_local(async move {
    let req = req_rx.await.expect("the request arrives");
    rsp_tx.send(req * 2).expect("the caller waits");
  })
  .detach();

  // mpsc: two senders block on a channel of two slots while one receiver
  // drains in batches.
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
    "sync: mutex {}, read sum {}, reader peak {}, rw {}, sem held {}, sem left {}, notify {}, oneshot {}, mpsc {} in {} batch, mpsc cap {}",
    *counter.try_lock().expect("the mutex is free"),
    read_sum.get(),
    peak_reader.get(),
    *rw.try_read().expect("the rwlock is free"),
    sem_held.get(),
    sem_left.get(),
    notify_cnt.get(),
    answer.get(),
    recv_cnt.get(),
    batch_cnt.get(),
    mpsc_cap.get(),
  );
}
```

示範在確定性單核上執行，輸出為 `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`。

## 介面

### 互斥鎖

`Mutex<T>` 提供 `new`、`try_lock`、`lock`、`is_locked`、`get_mut` 與 `into_inner`。`lock` 回傳 `MutexLockFut`，等待者依 FIFO 排隊；`MutexGuard` 實作 `Deref` 與 `DerefMut`，析構時把鎖交給隊首。`Mutex` 還實作 `Default`、`From<T>` 與 `Debug`。

### 讀寫鎖

`RwLock<T>` 提供 `new`、`try_read`、`try_write`、`read`、`write`、`get_mut` 與 `into_inner`。`RwLockReadFut` 與 `RwLockWriteFut` 分別產出 `RwLockReadGuard` 與 `RwLockWriteGuard`。佇列非空時新讀者不再插隊，釋放寫鎖時一次放行隊首連續的讀者。

### 訊號量

`Semaphore::new` 建立訊號量，許可上限為 `MAX_PERMIT`。`acquire(n)` 回傳 `AcquireFut`，等待者依 FIFO 獲取；`try_acquire(n)` 立即回傳 `SemaphorePermit` 或 `TryAcquireError`。`add_permit`、`forget_permit`、`available_permit`、`is_closed` 與 `close` 管理許可數量與關閉狀態。`SemaphorePermit` 提供 `cnt`、`forget`、`split` 與 `merge`，析構時自動歸還許可。

### 通知

`Notify` 提供 `new`、`notified`、`notify_one` 與 `notify_waiter_li`。`notify_one` 喚起隊首等待者，沒有等待者時存留一次許可；`notify_waiter_li` 廣播喚起呼叫時已排隊的等待者。`Notified` 實作 `Future<Output = ()>`，`enable` 可以在不提供喚起器的情况下預先登記。

### 單值通道

`oneshot::channel::<T>()` 回傳 `(Sender<T>, Receiver<T>)`。`Sender::send` 消耗自身並寫入唯一的值，`is_closed` 與 `closed` 查詢或等待接收端關閉。`Receiver` 本身是 `Future<Output = Result<T, RecvError>>`，`try_recv` 與 `close` 構成同步路徑。

### 多生產者單消費者通道

`mpsc::channel::<T>(cap)` 回傳可複製的 `Sender<T>` 與唯一的 `Receiver<T>`，`cap` 必須大於零。

`Sender` 提供 `send`、`try_send`、`is_closed`、`len`、`is_empty`、`capacity` 與 `max_capacity`。緩衝區在首次發送時才配置，按需增長到 `cap`；槽位耗盡時 `send` 回傳 `SendFut`，把發送者依 FIFO 掛起。

`Receiver` 提供 `recv`、`recv_many`、`try_recv`、`close`、`is_closed`、`len`、`is_empty`、`capacity` 與 `max_capacity`。`recv_many(out, limit)` 一次搬運至多 `limit` 個值並回傳數量；回傳 `0` 表示通道已關閉且排空，或 `limit` 本身為零。`close` 停止接收新值，並以 `SendError` 喚起被阻塞的發送者。

### 錯誤

`TryLockError::WouldBlock` 表示非阻塞加鎖失敗。`TryAcquireError` 區分 `Closed` 與 `NoPermit`，`ClosedError` 表示訊號量已關閉。`TryRecvError` 區分 `Empty` 與 `Closed`，`RecvError` 表示單值通道已關閉。`SendError<T>` 與 `TrySendError<T>` 保留未能發送的値，後者區分 `Full` 與 `Closed`，並提供 `into_inner`。
