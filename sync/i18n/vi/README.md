[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Các primitive đồng bộ hóa đơn lõi của hio, bao gồm mutex, khóa đọc-ghi, semaphore, thông báo và hai loại kênh.

Khi chạy, mỗi luồng hệ điều hành độc chiếm một nhân thực thi và các primitive không bao giờ được chia sẻ giữa các luồng, nên toàn bộ trạng thái được quản lý bằng các cell thông thường, còn đường dẫn nóng không chứa lệnh nguyên tử. Các trình chờ của mutex, khóa đọc-ghi, semaphore, thông báo và kênh nhiều nhà sản xuất đặt nút trên ngăn xếp của bên gọi rồi liên kết vào danh sách liên kết xâm nhập; việc treo, đánh thức và hủy đều không cấp phát bộ nhớ; kênh một giá trị chỉ cấp phát `Rc` cho một trạng thái dùng chung duy nhất. Khi giải phóng tài nguyên, quyền sở hữu được chuyển trực tiếp cho trình chờ ở đầu hàng đợi, nhờ đó không gây hiện tượng đánh thức hàng loạt cũng không bỏ sót lần đánh thức nào.

## Các điểm thiết kế chính

- An toàn khi hủy: khi `select` hoặc cơ chế hết thời gian chờ thả Future đang chờ, nút được gỡ chính xác khỏi danh sách liên kết; những trình chờ đã nhận quyền sở hữu sẽ trả lại tài nguyên và tiếp tục đánh thức các trình chờ phía sau.
- Ưu tiên trình ghi: ngay khi hàng đợi của khóa đọc-ghi không còn trống, trình đọc mới không được chen lên trước, tránh luồng trình đọc liên tục khiến trình ghi bị đói.
- Đáp ứng một phần: một lần giải phóng của semaphore có thể đáp ứng trước một phần yêu cầu của trình chờ ở đầu hàng đợi, các permit còn lại được giữ cho vòng tiếp theo, không làm mất thứ tự lẫn permit.
- Bộ đệm lười: kênh nhiều nhà sản xuất, một người tiêu thụ chỉ cấp phát ở lần gửi đầu tiên, tăng dần đến dung lượng được yêu cầu và tự động thu nhỏ sau thời gian dài có mức chiếm dụng thấp.

## Bố cục tệp

| Tệp                     | Nội dung                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Tổng quan ở cấp gói, các mục xuất công khai và nút chờ dùng chung. |
| `src/error.rs`          | Các kiểu lỗi liên quan đến khóa, permit và kênh.                   |
| `src/mutex.rs`          | Mutex, mutex guard và Future chờ.                                  |
| `src/rwlock.rs`         | Khóa đọc-ghi, guard đọc, guard ghi và hai Future chờ.              |
| `src/sem.rs`            | Semaphore đếm, đối tượng thuê permit và Future chờ.                |
| `src/notify.rs`         | Thông báo một lần và thông báo quảng bá.                           |
| `src/oneshot.rs`        | Kênh một giá trị.                                                  |
| `src/mpsc.rs`           | Kênh nhiều nhà sản xuất, một người tiêu thụ có giới hạn.           |
| `examples/sync_core.rs` | Bản demo chạy cả sáu primitive trên một ngữ cảnh đơn lõi.          |

## Sử dụng và giao diện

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

Bản demo chạy trên một lõi đơn theo cách xác định, với đầu ra là `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Giao diện

### Mutex

`Mutex<T>` cung cấp `new`, `try_lock`, `lock`, `is_locked`, `get_mut` và `into_inner`. `lock` trả về `MutexLockFut`, các trình chờ xếp hàng theo FIFO; `MutexGuard` triển khai `Deref` và `DerefMut`, khi bị hủy sẽ chuyển khóa cho trình chờ ở đầu hàng đợi. `Mutex` cũng triển khai `Default`, `From<T>` và `Debug`.

### Khóa đọc-ghi

`RwLock<T>` cung cấp `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` và `into_inner`. `RwLockReadFut` và `RwLockWriteFut` lần lượt tạo ra `RwLockReadGuard` và `RwLockWriteGuard`. Khi hàng đợi không trống, trình đọc mới không được chen lên trước; khi giải phóng khóa ghi, tất cả các trình đọc liên tiếp ở đầu hàng đợi được cho qua cùng một lúc.

### Semaphore

`Semaphore::new` tạo một semaphore với giới hạn permit là `MAX_PERMIT`. `acquire(n)` trả về `AcquireFut`, các trình chờ nhận permit theo FIFO; `try_acquire(n)` trả về ngay `SemaphorePermit` hoặc `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` và `close` quản lý số lượng permit cùng trạng thái đóng. `SemaphorePermit` cung cấp `cnt`, `forget`, `split` và `merge`, đồng thời tự động trả lại permit khi bị hủy.

### Thông báo

`Notify` cung cấp `new`, `notified`, `notify_one` và `notify_waiter_li`. `notify_one` đánh thức trình chờ ở đầu hàng đợi, hoặc lưu lại một permit nếu không có trình chờ nào; `notify_waiter_li` phát quảng bá để đánh thức các trình chờ đã xếp hàng tại thời điểm gọi. `Notified` triển khai `Future<Output = ()>`, còn `enable` có thể đăng ký trước mà không cần cung cấp waker.

### Kênh một giá trị

`oneshot::channel::<T>()` trả về `(Sender<T>, Receiver<T>)`. `Sender::send` tiêu thụ chính nó và ghi giá trị duy nhất, còn `is_closed` và `closed` truy vấn hoặc chờ đầu nhận đóng. Bản thân `Receiver` là `Future<Output = Result<T, RecvError>>`, còn `try_recv` và `close` tạo thành đường dẫn đồng bộ.

### Kênh nhiều nhà sản xuất, một người tiêu thụ

`mpsc::channel::<T>(cap)` trả về `Sender<T>` có thể nhân bản và `Receiver<T>` duy nhất, trong đó `cap` phải lớn hơn 0.

`Sender` cung cấp `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` và `max_capacity`. Bộ đệm chỉ được cấp phát ở lần gửi đầu tiên và tăng dần theo nhu cầu đến `cap`; khi hết vị trí, `send` trả về `SendFut` và treo các trình gửi theo thứ tự FIFO.

`Receiver` cung cấp `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` và `max_capacity`. `recv_many(out, limit)` chuyển tối đa `limit` giá trị trong một lần và trả về số lượng; việc trả về `0` biểu thị kênh đã đóng và được xả hết, hoặc bản thân `limit` bằng 0. `close` ngừng nhận giá trị mới và đánh thức các trình gửi bị chặn bằng `SendError`.

### Lỗi

`TryLockError::WouldBlock` biểu thị thao tác khóa không chặn đã thất bại. `TryAcquireError` phân biệt `Closed` và `NoPermit`, còn `ClosedError` biểu thị semaphore đã đóng. `TryRecvError` phân biệt `Empty` và `Closed`, còn `RecvError` biểu thị kênh một giá trị đã đóng. `SendError<T>` và `TrySendError<T>` giữ lại giá trị chưa gửi được; kiểu sau phân biệt `Full` và `Closed`, đồng thời cung cấp `into_inner`.
