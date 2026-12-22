[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio-nun tək-çəkrə sinxronizasiya primitivləri; qarşılıqlı qısmı kilid, oxu-yazma kilidi, semfor, bildiriş və iki kanal növünü əhatə edir.

Runtime-da hər əməri sistemi iş parçacığı bir icra nüvəsini yalnız özünə aid edir; primitivlər heç vaxt iş parçacığı səviyyəsində paylaşılmadığından bütün vəziyyət adi `Cell`-lərlə daşınır, isti yolda atomik əmrlər yoxdur. Qarşılıqlı qısmı kilid, oxu-yazma kilidi, semfor, bildiriş və çox istehmalçı kanallarının gözləyiciləri düyünləri çağıran tərəfin yığın üzərinə qoyaraq invaziv zəncirə asırırlar; asılma, oyanma və ləğv heç vaxt yaddaş ayırmır. Tək qiymətli kanal yalnız bir ortaq vəziyyət üçün `Rc` ayırır. Resursların azad edilməsi zamanı sahiblik birbaşa növbənin başındakıya ötürülür — nə qırışqan effekti yaranır, nə də heç bir oyanma itir.

## Dizayn xüsusiyyətləri

- Ləğv təhlükəsizliyi: `select` və ya timeout gözləyən Future-ləri atdıqda zəncirdən dəqiq çıxarma aparılır; sahibliyi əldə etmiş gözləyicilər resursları qaytarır və ardıcı gözləyiciləri oyanmağa davam edir.
- Yazanlara üstünlük: Oxu-yazma kilidinin növbəsi boş olmaya bilməz, yeni oxucular növbəyə girmir — bu, davamlı oxucu axınının yazanı aclandırmasını (starvation) qarşısını alır.
- Qismən doldurma: Semforun bir azad edilməsi növbənin başındakı gözləyicinin qismən tələbini öncədən ödəyə bilər; qalan icazələr növbəti dövrə qalır — ardıcıllıq da icazələr də itmir.
- Gecikmiş bufer: Çox istehmalçı tək istehlakçı kanalı yalnız ilk göndərmə zamanı ayrılır, istənən tutuma qədər artır və uzun müddət aşağı istifadədən sonra avtomatik azalır.

## Fayl düzülüsü

| Fayl                    | Məzmun                                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paket səviyyəsində icmal, ictimasi ixrac və ortaq gözləmə düyünü.        |
| `src/error.rs`          | Kilid, icazə və kanalların xəta növləri.                                 |
| `src/mutex.rs`          | Qarşılıqlı qısmı kilid, kilid qoruyucusu və gözləmə Future.              |
| `src/rwlock.rs`         | Oxu-yazma kilidi, oxu qoruyucusu, yazı qoruyucusu və iki gözləmə Future. |
| `src/sem.rs`            | Sayıcı semfor, icazə icarəsi və gözləmə Future.                          |
| `src/notify.rs`         | Tək və yayım bildirişləri.                                               |
| `src/oneshot.rs`        | Tək qiymətli kanal.                                                      |
| `src/mpsc.rs`           | Məhdud çox istehmalçı tək istehlakçı kanalı.                             |
| `examples/sync_core.rs` | Tək-çəkrə kontekstində altı primitivin hamısını işlədən demo.            |

## İstifadə və interfeys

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

Demo deterministik tək-çəkrə üzərində işləyir; çıxış `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`-dir.

## Interfeys

### Qarşılıqlı qısmı kilid

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` və `into_inner` təmin edir. `lock` `MutexLockFut` qaytarır; gözləyicilər FIFO növbəsində sıralanır. `MutexGuard` `Deref` və `DerefMut`-u həyata keçirir, ləğv zamanı kilidi növbənin başındakına ötürür. `Mutex` əlavə olaraq `Default`, `From<T>` və `Debug`-u da həyata keçirir.

### Oxu-yazma kilidi

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` və `into_inner` təmin edir. `RwLockReadFut` və `RwLockWriteFut` müvafiq olaraq `RwLockReadGuard` və `RwLockWriteGuard` hasilə verir. Növbə boş olmaya bilməz yeni oxucular növbəyə girmir; yazı kilidinin azad edilməsi zamanı növbənin başındakı ardıcıl oxucular bir qədər azad olunur.

### Semfor

`Semaphore::new` semfor yaradır; icazə tavanı `MAX_PERMIT`-dir. `acquire(n)` `AcquireFut` qaytarır; gözləyicilər FIFO növbəsi ilə alır. `try_acquire(n)` dərhal `SemaphorePermit` və ya `TryAcquireError` qaytarır. `add_permit`, `forget_permit`, `available_permit`, `is_closed` və `close` icazə miqdarını və bağlanma vəziyyətini idarə edir. `SemaphorePermit` `cnt`, `forget`, `split` və `merge` təmin edir; ləğv zamanı icazə avtomatik qaytarılır.

### Bildiriş

`Notify` `new`, `notified`, `notify_one` və `notify_waiter_li` təmin edir. `notify_one` növbənin başındakı gözləyicini oyanmağa gətirir; gözləyici olmasa bir növbəti icazə saxlanılır. `notify_waiter_li` çağırış zamanı növbədə artıq sıralanmış gözləyicilərə yayım oyanmağa gətirir. `Notified` `Future<Output = ()>`-ni həyata keçirir; `enable` oyanma təchizatı olmadan öncədən qeydə almağa imkan verir.

### Tək qiymətli kanal

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` qaytarır. `Sender::send` özünü istehlak edərək tək qiyməti yazır; `is_closed` və `closed` qəbuledicinin bağlanmasını soruşur və ya gözləyir. `Receiver` öz-özlüyündə `Future<Output = Result<T, RecvError>>`-dur; `try_recv` və `close` sinxron yol təşkil edir.

### Çox istehmalçı tək istehlakçı kanalı

`mpsc::channel::<T>(cap)` klonlanıla bilən `Sender<T>` və tək `Receiver<T>` qaytarır; `cap` sıfırdan böyük olmalıdır.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` və `max_capacity` təmin edir. Bufer yalnız ilk göndərmə zamanı ayrılır, `cap`-a qədər artır. Yerlər tükənəndə `send` `SendFut` qaytarır və göndərəni FIFO növbəsi ilə asır.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` və `max_capacity` təmin edir. `recv_many(out, limit)` bir qədər maksimum `limit` sayda qiyməti köçürür və sayı qaytarır; `0` qaytarılsa, kanalı bağlanmış və boşalmış və ya `limit` özü sıfırdır. `close` yeni qiymətlərin qəbulunu dayandırır və bloklanmış göndəranları `SendError` ilə oyanmağa gətirir.

### Xəta

`TryLockError::WouldBlock` bloklanmayan kilidin uğursuz olduğunu göstərir. `TryAcquireError` `Closed` və `NoPermit`-i fərqləndirir; `ClosedError` semforun bağlanmış olduğunu göstərir. `TryRecvError` `Empty` və `Closed`-i fərqləndirir; `RecvError` tək qiymətli kanalın bağlanmış olduğunu göstərir. `SendError<T>` və `TrySendError<T>` göndərilə bilməyən qiyməti saxlayır; ikincisi `Full` və `Closed`-i fərqləndirir və `into_inner` təmin edir.
