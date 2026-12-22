[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio의 단일 코어 동기화 원시입니다. 뮤텍스락, 읽기-쓰기 잠금, 세마포, 알림 및 두 종류의 채널을 포괄합니다.

러타임에서 각 OS 스레드는 실행 코어를 하나씩 독점하고, 원시primitive는 절대 스레드 간에 공유되지 않으므로 전체 상태는 일반 셀이 담당하며 열 경로에는 원자 명령이 없습니다. 뮤텍스락, 읽기-쓰기 잠금, 세마포, 알림 및 다중 생산자 채널의 대기자는 호출자 스택에 노드를 배치해 침습형 연결 리스트에 연결합니다. 중단·깨우기·취소는 모두 메모리를 할당하지 않으며, 단일 값 채널은 하나의 공유 상태에 대해서만 `Rc`를 할당합니다. 리소스 해제 시 소유권을 대기열 선두에 직접 전달하여 썬더링 허드도 발생하지 않고 깨우기 누락도 없습니다.

## 설계 포인트

- 취소 안전: `select` 또는 타임아웃으로 대기 Future를 폐기할 때 노드를 정확히 리스트에서 제거합니다. 소유권을 이미 취득한 대기자는 리소스를 반환하고 후속 대기자를 계속 깨웁니다.
- 쓰기 우선: 읽기-쓰기 잠금의 대기열이 비어 있지 않으면 새 독자는 선두에 끼어들지 못하여, 연속된 독자의 흐름이 작성자를 기아 상태로 몰아가는 것을 방지합니다.
- 부분 충족: 세마포의 한 번의 해제로 대기열 선두 대기자의 일부 요청을 먼저 충족하고 남은 퍼밋은 다음 라운드에 넘깁니다. 순서도, 퍼밋도 잃지 않습니다.
- 지연 버퍼링: 다중 생산자-단일 소비자 채널은 최초 전송 시에야 버퍼를 할당하며, 요청한 용량까지 성장합니다. 장기간 저 점유 시에는 자동으로 축소됩니다.

## 파일 구조

| 파일                    | 내용                                                         |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | 패키지 개요, 공개 내보내기 및 공유 대기 노드.                |
| `src/error.rs`          | 잠금, 퍼밋 및 채널의 오류 유형.                              |
| `src/mutex.rs`          | 뮤텍스락, 뮤텍스 가드 및 대기 Future.                        |
| `src/rwlock.rs`         | 읽기-쓰기 잠금, 읽기 가드, 쓰기 가드 및 두 가지 대기 Future. |
| `src/sem.rs`            | 카운팅 세마포, 퍼밋 리스 및 대기 Future.                     |
| `src/notify.rs`         | 단일 및 브로드캐스트 알림.                                   |
| `src/oneshot.rs`        | 단일 값 채널.                                                |
| `src/mpsc.rs`           | 유계 다중 생산자-단일 소비자 채널.                           |
| `examples/sync_core.rs` | 단일 코어 컨텍스트에서 여섯 가지 원시를 모두 실행하는 데모.  |

## 사용 및 인터페이스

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

데모는 결정적 단일 코어에서 실행되며, 출력은 `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`입니다.

## 인터페이스

### 뮤텍스락

`Mutex<T>`는 `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, `into_inner`를 제공합니다. `lock`은 `MutexLockFut`을 반환하며, 대기자는 FIFO 순서로 줄을 섭니다. `MutexGuard`는 `Deref`와 `DerefMut`를 구현하고, 소멸 시 잠금을 대기열 선두에 전달합니다. `Mutex`는 `Default`, `From<T>`, `Debug`도 구현합니다.

### 읽기-쓰기 잠금

`RwLock<T>`는 `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, `into_inner`를 제공합니다. `RwLockReadFut`과 `RwLockWriteFut`은 각각 `RwLockReadGuard`와 `RwLockWriteGuard`를 생성합니다. 대기열이 비어 있지 않으면 새 독자는 선두에 끼어들지 않으며, 쓰기 잠금 해제 시 선두의 연속된 독자를 한꺼번에 통과시킵니다.

### 세마포

`Semaphore::new`로 세마포를 생성하며, 퍼밋 상한은 `MAX_PERMIT`입니다. `acquire(n)`은 `AcquireFut`을 반환하고, 대기자는 FIFO 순서로 획득합니다. `try_acquire(n)`은 즉시 `SemaphorePermit` 또는 `TryAcquireError`를 반환합니다. `add_permit`, `forget_permit`, `available_permit`, `is_closed`, `close`로 퍼밋 수량과 닫힘 상태를 관리합니다. `SemaphorePermit`은 `cnt`, `forget`, `split`, `merge`를 제공하며, 소멸 시 퍼밋을 자동으로 반환합니다.

### 알림

`Notify`는 `new`, `notified`, `notify_one`, `notify_waiter_li`를 제공합니다. `notify_one`은 대기열 선두 대기자를 깨우며, 대기자가 없으면 다음 허가를 저장합니다. `notify_waiter_li`는 호출 시점에 이미 줄을 선 대기자를 브로드캐스트로 깨웁니다. `Notified`는 `Future<Output = ()>`를 구현하며, `enable`은 웨이크어를 제공하지 않고도 사전 등록할 수 있습니다.

### 단일 값 채널

`oneshot::channel::<T>()`은 `(Sender<T>, Receiver<T>)`를 반환합니다. `Sender::send`는 자신을 소모하고 유일한 값을 기록하며, `is_closed`와 `closed`로 수신 측 닫힘을 조회하거나 대기합니다. `Receiver` 자체가 `Future<Output = Result<T, RecvError>>`이며, `try_recv`과 `close`로 동기 경로를 구성합니다.

### 다중 생산자-단일 소비자 채널

`mpsc::channel::<T>(cap)`은 복제 가능한 `Sender<T>`와 유일한 `Receiver<T>`를 반환하며, `cap`는 0보다 커야 합니다.

`Sender`는 `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity`를 제공합니다. 버퍼는 최초 전송 시에야 할당되며, 필요에 따라 `cap`까지 성장합니다. 슬롯이 고갈되면 `send`는 `SendFut`을 반환하고, 전송자를 FIFO 순서로 중단합니다.

`Receiver`는 `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, `max_capacity`를 제공합니다. `recv_many(out, limit)`은 한 번에 최대 `limit`개의 값을 이동하고 개수를 반환합니다. `0`을 반환하면 채널이 닫혀 비어 있음을, 또는 `limit` 자체가 0임을 의미합니다. `close`는 새 값 수신을 중단하고, `SendError`로 막힌 전송자를 깨웁니다.

### 오류

`TryLockError::WouldBlock`은 비차단 잠금 획득 실패를 나타냅니다. `TryAcquireError`는 `Closed`와 `NoPermit`을 구분하고, `ClosedError`는 세마포가 닫혔음을 의미합니다. `TryRecvError`는 `Empty`와 `Closed`를 구분하며, `RecvError`는 단일 값 채널이 닫혔음을 나타냅니다. `SendError<T>`와 `TrySendError<T>`는 전송하지 못한 값을 보존하며, 후자는 `Full`과 `Closed`를 구분하고 `into_inner`를 제공합니다.
