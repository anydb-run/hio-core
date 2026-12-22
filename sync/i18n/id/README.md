[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitif sinkronisasi single-core hio, mencakup mutex, read-write lock, semaphore, notifikasi, dan dua jenis channel.

Dalam runtime, setiap thread OS memiliki satu core eksekusi secara eksklusif; primitif tidak pernah dibagikan antar-thread, sehingga seluruh status ditangani oleh sel biasa, dan jalur panas bebas dari instruksi atomik. Waiter dari mutex, read-write lock, semaphore, notifikasi, dan channel multi-producer menempatkan node di stack pemanggil dan terhubung ke linked list invasif; suspend, wake, dan cancel tidak mengalokasikan memori; channel single-value hanya mengalokasikan `Rc` untuk satu status bersama. Saat melepas sumber daya, kepemilikan langsung diserahkan ke kepala antrean—tanpa thundering herd, dan tanpa kehilangan wake.

## Poin Desain

- Pembatalan aman: saat `select` atau timeout membuang Future yang menunggu, unlink dilakukan secara tepat; waiter yang telah memperoleh kepemilikan akan mengembalikan sumber daya dan melanjutkan membangunkan waiter berikutnya.
- Prioritas penulis: begitu antrean read-write lock tidak kosong, pembaca baru tidak lagi melewati antrean, mencegah aliran pembaca berkelanjutan kelaparan penulis.
- Pengisian parsial: satu pelepasan semaphore dapat memenuhi sebagian permintaan waiter di kepala antrean terlebih dahulu, sisa izin ditinggalkan untuk putaran berikutnya; urutan dan izin tidak akan hilang.
- Penyangga tertunda: channel multi-producer single-consumer baru dialokasikan saat pengiriman pertama, tumbuh hingga kapasitas yang diminta, dan menyusut otomatis setelah lama tidak banyak terpakai.

## Tata Letak File

| File                    | Isi                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Ringkasan tingkat paket, ekspor publik, dan node tunggu bersama.  |
| `src/error.rs`          | Tipe error untuk lock, izin, dan channel.                         |
| `src/mutex.rs`          | Mutex, mutex guard, dan Future tunggu.                            |
| `src/rwlock.rs`         | Read-write lock, read guard, write guard, dan dua Future tunggu.  |
| `src/sem.rs`            | Semaphore penghitung, sewa izin, dan Future tunggu.               |
| `src/notify.rs`         | Notifikasi satu kali dan broadcast.                               |
| `src/oneshot.rs`        | Channel single-value.                                             |
| `src/mpsc.rs`           | Channel multi-producer single-consumer berbatas.                  |
| `examples/sync_core.rs` | Demonstrasi menjalankan keenam primitif pada konteks single-core. |

## Penggunaan dan Antarmuka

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

Demonstrasi berjalan pada single-core deterministik, dengan output `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Antarmuka

### Mutex

`Mutex<T>` menyediakan `new`, `try_lock`, `lock`, `is_locked`, `get_mut`, dan `into_inner`. `lock` mengembalikan `MutexLockFut`, waiter antre dalam urutan FIFO; `MutexGuard` mengimplementasikan `Deref` dan `DerefMut`, saat destruksi kunci diserahkan ke kepala antrean. `Mutex` juga mengimplementasikan `Default`, `From<T>`, dan `Debug`.

### Read-Write Lock

`RwLock<T>` menyediakan `new`, `try_read`, `try_write`, `read`, `write`, `get_mut`, dan `into_inner`. `RwLockReadFut` dan `RwLockWriteFut` masing-masing menghasilkan `RwLockReadGuard` dan `RwLockWriteGuard`. Saat antrean tidak kosong, pembaca baru tidak lagi melewati antrean; saat write lock dilepas, pembaca beruntun di kepala antrean dilepaskan sekaligus.

### Semaphore

`Semaphore::new` membuat semaphore dengan batas izin `MAX_PERMIT`. `acquire(n)` mengembalikan `AcquireFut`, waiter memperoleh izin dalam urutan FIFO; `try_acquire(n)` segera mengembalikan `SemaphorePermit` atau `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed`, dan `close` mengelola jumlah izin dan status penutupan. `SemaphorePermit` menyediakan `cnt`, `forget`, `split`, dan `merge`; izin dikembalikan otomatis saat destruksi.

### Notifikasi

`Notify` menyediakan `new`, `notified`, `notify_one`, dan `notify_waiter_li`. `notify_one` membangunkan waiter di kepala antrean; jika tidak ada waiter, izin disimpan untuk satu kali berikutnya; `notify_waiter_li` mem-broadcast membangunkan waiter yang sudah antre saat pemanggilan. `Notified` mengimplementasikan `Future<Output = ()>`, dan `enable` dapat mendaftarkan sebelumnya tanpa menyediakan waker.

### Channel Single-Value

`oneshot::channel::<T>()` mengembalikan `(Sender<T>, Receiver<T>)`. `Sender::send` mengonsumsikan dirinya sendiri dan menulis satu-satunya nilai; `is_closed` dan `closed` memeriksa atau menunggu penutupan sisi penerima. `Receiver` sendiri adalah `Future<Output = Result<T, RecvError>>`; `try_recv` dan `close` membentuk jalur sinkron.

### Channel Multi-Producer Single-Consumer

`mpsc::channel::<T>(cap)` mengembalikan `Sender<T>` yang dapat diklon dan `Receiver<T>` tunggal; `cap` harus lebih besar dari nol.

`Sender` menyediakan `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity`, dan `max_capacity`. Buffer baru dialokasikan saat pengiriman pertama, tumbuh sesuai kebutuhan hingga `cap`; saat slot habis, `send` mengembalikan `SendFut` dan menggantungkan pengirim dalam urutan FIFO.

`Receiver` menyediakan `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity`, dan `max_capacity`. `recv_many(out, limit)` memindahkan hingga `limit` nilai sekaligus dan mengembalikan jumlahnya; mengembalikan `0` berarti channel sudah ditutup dan kosong, atau `limit` itu sendiri nol. `close` menghentikan penerimaan nilai baru dan membangunkan pengirim yang terblokir dengan `SendError`.

### Error

`TryLockError::WouldBlock` menunjukkan kegagalan lock non-blocking. `TryAcquireError` membedakan `Closed` dan `NoPermit`; `ClosedError` menunjukkan semaphore sudah ditutup. `TryRecvError` membedakan `Empty` dan `Closed`; `RecvError` menunjukkan channel single-value sudah ditutup. `SendError<T>` dan `TrySendError<T>` menyimpan nilai yang gagal dikirim; yang terakhir membedakan `Full` dan `Closed`, serta menyediakan `into_inner`.
