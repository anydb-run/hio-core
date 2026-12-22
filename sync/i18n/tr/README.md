[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio'nun tek çekirdek eşzamanlılık ilkeleleri; mutex, okuma-yazma kilidi, semaför, bildirim ve iki tür kanalı kapsar.

Çalışma zamanında her işletim sistemi iş parçacığı tek bir yürütme çekirdeğini münhasıran kullanır; ilkel asla iş parçacıkları arasında paylaşılmaz, bu yüzden tüm durum sıradan hücreler tarafından taşınır ve sıcak yollarda atomik talimat yoktur. Mutex, okuma-yazma kilidi, semaför, bildirim ve çok üretici kanalların bekleyenleri, düğümleri çağıranın yığınına yerleştirerek içine gömülü bağlı listeye ekler; askıya alma, uyandırma ve iptal hiçbir zaman bellek ayırmaz. Tek değer kanalı yalnızca paylaşılan durum için tek bir `Rc` ayırır. Kaynak serbest bırakılırken sahiplik doğrudan kuyruk başına devredilir; ne sürü etkisi oluşur ne de uyandırma kaçırılır.

## Tasarım Noktaları

- İptal güvenliği: `select` veya zaman aşımında bekleyen Future'ün atılması sırasında düğüm hassas biçimde listeden çıkarılır; sahipliği zaten almış olan bekleyen, kaynağı iade eder ve ardından gelen bekleyenleri uyandırmaya devam eder.
- Yazıcı önceliği: Okuma-yazma kilidi kuyruğu boş olmaya başlayınca yeni okuyucular kuyruk atlamaz; bu, sürekli okuyucu akışının yazıcıyı aç bırakmasını önler.
- Kısmi doldurma: Semaförün bir serbest bırakma işlemi, kuyruk başındaki bekleyenin talebinin yalnızca bir kısmını karşılayabilir; kalan izinler sonrasına bırakılır. Ne sıra ne de izin kaybolmaz.
- Erteleilmiş tampon: Çok üretici tek tüketicili kanal, ilk gönderimde ayırılır ve istenen kapasiteye kadar büyür; uzun süre düşük kullanım sonrası otomatik olarak küçülür.

## Dosya Düzeni

| Dosya                   | İçerik                                                                    |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paket düzeyi özet, açık dışa aktarmalar ve paylaşılan bekleme düğümü.     |
| `src/error.rs`          | Kilit, izin ve kanal hata türleri.                                        |
| `src/mutex.rs`          | Mutex, mutex muhafızı ve bekleme Future.                                  |
| `src/rwlock.rs`         | Okuma-yazma kilidi, okuma muhafızı, yazma muhafızı ve iki bekleme Future. |
| `src/sem.rs`            | Sayaçlı semaför, izin kirası ve bekleme Future.                           |
| `src/notify.rs`         | Tek seferlik ve yayın bildirimi.                                          |
| `src/oneshot.rs`        | Tek değer kanalı.                                                         |
| `src/mpsc.rs`           | Sınırlı çok üretici tek tüketicili kanal.                                 |
| `examples/sync_core.rs` | Altı ilkinin tamamını tek çekirdek bağlamında çalıştıran demo.            |

## Kullanım ve Arayüz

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

Demo, deterministik tek çekirdekte çalışır; çıktı `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2` şeklindedir.

## Arayüz

### Mutex

`Mutex<T>`, `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ve `into_inner` sağlar. `lock`, `MutexLockFut` döndürür; bekleyenler FIFO sırasına girer. `MutexGuard`, `Deref` ve `DerefMut` uygular; muhafız düşürüldüğünde kilit kuyruk başına devredilir. `Mutex` ayrıca `Default`, `From<T>` ve `Debug` uygular.

### Okuma-Yazma Kilidi

`RwLock<T>`, `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ve `into_inner` sağlar. `RwLockReadFut` ve `RwLockWriteFut` sırasıyla `RwLockReadGuard` ve `RwLockWriteGuard` üretir. Kuyruk boş değilken yeni okuyucular kuyruk atlamaz; yazma kilidi serbest bırakıldığında kuyruk başındaki ardışık okuyucular bir seferde serbest bırakılır.

### Semaför

`Semaphore::new` semaförü oluşturur; izin üst sınırı `MAX_PERMIT`'tir. `acquire(n)`, `AcquireFut` döndürür; bekleyenler FIFO sırasıyla izin alır. `try_acquire(n)`, anında `SemaphorePermit` veya `TryAcquireError` döndürür. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ve `close`, izin sayısını ve kapanma durumunu yönetir. `SemaphorePermit`, `cnt`, `forget`, `split` ve `merge` sağlar; imha edildikçe izin otomatik olarak iade edilir.

### Bildirim

`Notify`, `new`, `notified`, `notify_one` ve `notify_waiter_li` sağlar. `notify_one`, kuyruk başındaki bekleyeni uyandırır; bekleyen yoksa bir sonraki izin için kayıt eder. `notify_waiter_li`, çağrı anında sırada bekleyen tüm bekleyenlere yayın yapar. `Notified`, `Future<Output = ()>` uygular; `enable`, uyandırıcı sağlamadan önceden kayıt yapılmasına olanak tanır.

### Tek Değer Kanalı

`oneshot::channel::<T>()`, `(Sender<T>, Receiver<T>)` döndürür. `Sender::send`, kendisini tüketir ve tek değeri yazar; `is_closed` ve `closed`, alıcının kapanıp kapanmadığını sorgular veya kapanmayı bekler. `Receiver` kendi `Future<Output = Result<T, RecvError>>`'dir; `try_recv` ve `close`, eşzamanlı yolu oluşturur.

### Çok Üretici Tek Tüketicili Kanal

`mpsc::channel::<T>(cap)`, klonlanabilir `Sender<T>` ve tekil `Receiver<T>` döndürür; `cap` sıfırdan büyük olmalıdır.

`Sender`, `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ve `max_capacity` sağlar. Tampon, ilk gönderimde ayırılır ve ihtiyaç halinde `cap` değerine kadar büyür; slotlar tükendiğinde `send`, `SendFut` döndürür ve üreticiyi FIFO sırasıyla askıya alır.

`Receiver`, `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ve `max_capacity` sağlar. `recv_many(out, limit)`, tek seferde en fazla `limit` sayıda değeri taşır ve sayıyı döndürür; `0` döndürülmesi, kanalın kapatılmış ve boşaltılmış olduğunu ya da `limit`'in kendisinin sıfır olduğunu gösterir. `close`, yeni değerlerin alınmasını durdurur ve bloke olan üreticileri `SendError` ile uyandırır.

### Hatalar

`TryLockError::WouldBlock`, blokeden olmayan kilit girişiminin başarısız olduğunu belirtir. `TryAcquireError`, `Closed` ile `NoPermit`'i ayırır; `ClosedError`, semaförün kapatılmış olduğunu belirtir. `TryRecvError`, `Empty` ile `Closed`'u ayırır; `RecvError`, tek değer kanalının kapatılmış olduğunu belirtir. `SendError<T>` ve `TrySendError<T>`, gönderilememiş değeri saklar; ikincisi `Full` ile `Closed`'u ayırır ve `into_inner` sağlar.
