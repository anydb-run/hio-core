[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio の単一コア同期プリミティブ。ミューテックス、読書ロック、セマフォ、通知、および 2 種類のチャネルをカバーする。

実行時には各 OS スレッドが 1 つの実行コアを専有し、プリミティブはスレッド間で共有されないため、すべての状態は通常のセルが担い、ホットパスには原子命令がない。ミューテックス、読書ロック、セマフォ、通知、マルチプロデューサーチャネルのウェイティングノードは呼び出し元スタック上に配置され、侵入型リンクリストに連結される。サスペンド、ウェイク、キャンセルいずれにもメモリ割り当ては発生しない。単値チャネルは共有状態 1 つに対するみ `Rc` を割り当てる。リソース解放時には所有権を先頭要素に直接渡し、サンダーヒードもウェイクの欠落も起こらない。

## 設計要点

- キャンセル安全: `select` またはタイムアウトで待ち Future を破棄した場合、ノードを正確にリンクリストから切り離す。所有権を取得済みのウェイターはリソースを返却し、後続のウェイターへのウェイクを継続する。
- ライター優先: 読書ロックのキューが一度空でなくなると、新しいリーダーは割り込まずに後ろに並び、持続的なリーダーの流れによるライターの飢死を防止する。
- 部分的な充てん: セマフォの 1 回の解放で、先頭ウェイターの要求の一部を先に満たすことができ、残りのパーミットは次のラウンドに回す。順序もパーミットも失われない。
- 遅延バッファリング: マルチプロデューサー・シングルコンシューマーチャネルは初回送信時にのみバッファを割り当て、要求容量まで増加し、長期間低占用が続いた後に自動的に縮小する。

## ファイル構成

| ファイル                | 内容                                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | パッケージレベルの概要、公開エクスポート、および共有ウェイティングノード。 |
| `src/error.rs`          | ロック、パーミット、チャネルのエラー型。                                   |
| `src/mutex.rs`          | ミューテックス、ミューテックスガード、および待ち Future。                  |
| `src/rwlock.rs`         | 読書ロック、リードガード、ライトガード、および 2 つの待ち Future。         |
| `src/sem.rs`            | カウントセマフォ、パーミットリース、および待ち Future。                    |
| `src/notify.rs`         | ワンショット通知とブロードキャスト通知。                                   |
| `src/oneshot.rs`        | 単値チャネル。                                                             |
| `src/mpsc.rs`           | 有界マルチプロデューサー・シングルコンシューマーチャネル。                 |
| `examples/sync_core.rs` | 単一コアコンテキストで全 6 種のプリミティブを実行するデモ。                |

## 使用とインターフェース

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

デモは決定論的な単一コア上で実行され、出力は `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` となる。

## インターフェース

### ミューテックス

`Mutex<T>` は `new`、`try_lock`、`lock`、`is_locked`、`get_mut`、`into_inner` を提供する。`lock` は `MutexLockFut` を返し、ウェイターは FIFO で並ぶ。`MutexGuard` は `Deref` と `DerefMut` を実装し、破棄時にロックを先頭要素に渡す。`Mutex` は `Default`、`From<T>`、`Debug` にも実装する。

### 読書ロック

`RwLock<T>` は `new`、`try_read`、`try_write`、`read`、`write`、`get_mut`、`into_inner` を提供する。`RwLockReadFut` と `RwLockWriteFut` はそれぞれ `RwLockReadGuard` と `RwLockWriteGuard` を生成する。キューが空でない場合、新しいリーダーは割り込まずに後ろに並び、ライトロック解放時には先頭から連続するリーダーをまとめて通過させる。

### セマフォ

`Semaphore::new` はセマフォを作成し、パーミット上限は `MAX_PERMIT`。`acquire(n)` は `AcquireFut` を返し、ウェイターは FIFO で取得する。`try_acquire(n)` は即座に `SemaphorePermit` または `TryAcquireError` を返す。`add_permit`、`forget_permit`、`available_permit`、`is_closed`、`close` でパーミット数とクローズ状態を管理する。`SemaphorePermit` は `cnt`、`forget`、`split`、`merge` を提供し、破棄時にパーミットを自動返却する。

### 通知

`Notify` は `new`、`notified`、`notify_one`、`notify_waiter_li` を提供する。`notify_one` は先頭のウェイターをウェイクし、ウェイターがいない場合は次のパーミットを保持する。`notify_waiter_li` は呼び出し時にすでにキューに入っているウェイター全員へブロードキャストでウェイクする。`Notified` は `Future<Output = ()>` を実装し、`enable` でウェーカーを提示せずに事前登録できる。

### 単値チャネル

`oneshot::channel::<T>()` は `(Sender<T>, Receiver<T>)` を返す。`Sender::send` は自身を消費し、唯一の値を書き込む。`is_closed` と `closed` は受信側のクローズを照会または待機する。`Receiver` 自身は `Future<Output = Result<T, RecvError>>` であり、`try_recv` と `close` が同期パスを構成する。

### マルチプロデューサー・シングルコンシューマーチャネル

`mpsc::channel::<T>(cap)` はクローン可能な `Sender<T>` と唯一の `Receiver<T>` を返し、`cap` はゼロより大きいこと。

`Sender` は `send`、`try_send`、`is_closed`、`len`、`is_empty`、`capacity`、`max_capacity` を提供する。バッファは初回送信時にのみ割り当てられ、必要に応じて `cap` まで増加する。スロットが枯渇すると `send` は `SendFut` を返し、送信者を FIFO でサスペンドする。

`Receiver` は `recv`、`recv_many`、`try_recv`、`close`、`is_closed`、`len`、`is_empty`、`capacity`、`max_capacity` を提供する。`recv_many(out, limit)` は 1 回で最大 `limit` 個の値を転送し、個数を返す。`0` が返された場合はチャネルがクローズかつ排空された、または `limit` 自体がゼロを意味する。`close` は新規値の受信を停止し、ブロッキング中の送信者を `SendError` でウェイクする。

### エラー

`TryLockError::WouldBlock` はブロッキングなしのロック取得失敗を示す。`TryAcquireError` は `Closed` と `NoPermit` を区別し、`ClosedError` はセマフォがクローズされたことを示す。`TryRecvError` は `Empty` と `Closed` を区別し、`RecvError` は単値チャネルがクローズされたことを示す。`SendError<T>` と `TrySendError<T>` は送信に失敗した値を保持し、後者は `Full` と `Closed` を区別し、`into_inner` を提供する。
