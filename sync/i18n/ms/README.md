[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitif penyegerakan satu teras hio, merangkumi mutex, kunci baca-tulis, semafor, notifikasi dan dua jenis saluran.

Pada masa jalan, setiap thread sistem pengendalian memegang satu teras pelaksanaan secara eksklusif; primitif tidak pernah dikongsi merentas thread, jadi semua keadaan dipikul oleh sel biasa, dan laluan panas tidak mempunyai arahan atom. Penunggu mutex, kunci baca-tulis, semafor, notifikasi dan saluran berbilang pengeluar meletakkan nod pada stack pemanggil dan mencantumkannya ke senarai berpaut intrusif; penggantungan, pembangunan dan pembatalan tidak memperuntukkan memori; saluran nilai tunggal hanya memperuntukkan `Rc` untuk satu keadaan dikongsi. Semasa melepaskan sumber, pemilikan terus diserahkan kepada ketua baris gilir, tanpa mencetuskan fenomena kumpulan terkejut dan tanpa kehilangan isyarat bangun.

## Perkara utama reka bentuk

- Keselamatan pembatalan: apabila `select` atau tamat masa membuang Future yang menunggu, pautan dilepaskan dengan tepat; penunggu yang sudah memperoleh pemilikan akan memulangkan sumber dan terus membangunkan penunggu berikutnya.
- Keutamaan penulis: sebaik sahaja baris gilir kunci baca-tulis tidak kosong, pembaca baharu tidak lagi memotong baris gilir, bagi mengelakkan aliran pembaca berterusan melaparkan penulis.
- Pengisian separa: satu pelepasan semafor boleh terlebih dahulu memenuhi sebahagian permintaan penunggu di hadapan baris gilir; permit yang tinggal ditinggalkan untuk pusingan berikutnya, dan kedua-dua urutan serta permit tidak akan hilang.
- Penimbalan tertunda: saluran berbilang pengeluar-pengguna tunggal hanya memperuntukkan pada penghantaran pertama, membesar sehingga kapasiti yang diminta, dan mengecil secara automatik selepas penggunaan rendah berpanjangan.

## Susun atur fail

| Fail                    | Kandungan                                                             |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Gambaran keseluruhan pakej, eksport awam dan nod menunggu dikongsi.   |
| `src/error.rs`          | Jenis ralat penguncian, permit dan saluran.                           |
| `src/mutex.rs`          | Mutex, guard mutex dan Future menunggu.                               |
| `src/rwlock.rs`         | Kunci baca-tulis, guard baca, guard tulis dan dua Future menunggu.    |
| `src/sem.rs`            | Semafor pengiraan, pajakan permit dan Future menunggu.                |
| `src/notify.rs`         | Notifikasi sekali dan siaran.                                         |
| `src/oneshot.rs`        | Saluran nilai tunggal.                                                |
| `src/mpsc.rs`           | Saluran berbilang pengeluar, pengguna tunggal, terbatas.              |
| `examples/sync_core.rs` | Demo yang menjalankan kesemua enam primitif dalam konteks satu teras. |

## Penggunaan dan antara muka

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

Demo dijalankan pada satu teras deterministik, output ialah `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Antara muka

### Mutex

`Mutex<T>` menyediakan `new`, `try_lock`, `lock`, `is_locked`, `get_mut` dan `into_inner`. `lock` mengembalikan `MutexLockFut`, dan penunggu beratur mengikut FIFO; `MutexGuard` melaksanakan `Deref` dan `DerefMut`, serta menyerahkan kunci kepada ketua baris gilir semasa dimusnahkan. `Mutex` juga melaksanakan `Default`, `From<T>` dan `Debug`.

### Kunci baca-tulis

`RwLock<T>` menyediakan `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` dan `into_inner`. `RwLockReadFut` dan `RwLockWriteFut` masing-masing menghasilkan `RwLockReadGuard` dan `RwLockWriteGuard`. Apabila baris gilir tidak kosong, pembaca baharu tidak lagi memotong baris; semasa melepaskan kunci tulis, pembaca berturut-turut di hadapan baris gilir dilepaskan sekali gus.

### Semafor

`Semaphore::new` mencipta semafor dengan had atas permit `MAX_PERMIT`. `acquire(n)` mengembalikan `AcquireFut`; penunggu memperoleh mengikut FIFO. `try_acquire(n)` mengembalikan `SemaphorePermit` atau `TryAcquireError` secara serta-merta. `add_permit`, `forget_permit`, `available_permit`, `is_closed` dan `close` mengurus bilangan permit dan keadaan penutupan. `SemaphorePermit` menyediakan `cnt`, `forget`, `split` dan `merge`, serta memulangkan permit secara automatik semasa dimusnahkan.

### Notifikasi

`Notify` menyediakan `new`, `notified`, `notify_one` dan `notify_waiter_li`. `notify_one` membangunkan penunggu di hadapan baris gilir; jika tiada penunggu, ia menyimpan satu permit; `notify_waiter_li` menyiarkan bangun kepada penunggu yang telah beratur semasa panggilan. `Notified` melaksanakan `Future<Output = ()>`, dan `enable` boleh mendaftar terlebih dahulu tanpa menyediakan waker.

### Saluran nilai tunggal

`oneshot::channel::<T>()` mengembalikan `(Sender<T>, Receiver<T>)`. `Sender::send` menggunakan dirinya sendiri dan menulis nilai tunggal; `is_closed` dan `closed` menyemak atau menunggu penerima ditutup. `Receiver` sendiri ialah `Future<Output = Result<T, RecvError>>`, manakala `try_recv` dan `close` membentuk laluan segerak.

### Saluran berbilang pengeluar, pengguna tunggal

`mpsc::channel::<T>(cap)` mengembalikan `Sender<T>` yang boleh diklon dan `Receiver<T>` tunggal; `cap` mesti lebih besar daripada sifar.

`Sender` menyediakan `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` dan `max_capacity`. Penimbal hanya diperuntukkan pada penghantaran pertama, dan membesar mengikut keperluan sehingga `cap`; apabila slot habis, `send` mengembalikan `SendFut`, menggantung penghantar mengikut FIFO.

`Receiver` menyediakan `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` dan `max_capacity`. `recv_many(out, limit)` memindahkan paling banyak `limit` nilai sekali gus dan mengembalikan bilangannya; pemulangan `0` bermaksud saluran telah ditutup dan dikosongkan, atau `limit` itu sendiri ialah sifar. `close` menghentikan penerimaan nilai baharu, dan membangunkan penghantar yang tersekat dengan `SendError`.

### Ralat

`TryLockError::WouldBlock` menandakan kegagalan penguncian bukan penyekat. `TryAcquireError` membezakan `Closed` dan `NoPermit`; `ClosedError` menandakan semafor telah ditutup. `TryRecvError` membezakan `Empty` dan `Closed`; `RecvError` menandakan saluran nilai tunggal telah ditutup. `SendError<T>` dan `TrySendError<T>` mengekalkan nilai yang tidak dapat dihantar; yang kedua membezakan `Full` dan `Closed`, serta menyediakan `into_inner`.
