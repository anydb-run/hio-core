[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ning bir yadroli sinxronizatsiya primitivlari mutex, o‘qish-yozish qulfi, semafor, bildirishnoma va ikki turdagi kanalni qamrab oladi.

Ish vaqtida har bir operatsion tizim oqimi bitta bajarish yadrosini eksklyuziv egallaydi; primitivlar hech qachon oqimlar o‘rtasida bo‘lishilmaydi, shu sababli butun holat oddiy kataklar tomonidan saqlanadi va issiq yo‘lda atomar ko‘rsatmalar yo‘q. Mutex, o‘qish-yozish qulfi, semafor, bildirishnoma va ko‘p ishlab chiqaruvchili kanal kutuvchilari tugunlarni chaqiruvchi stekiga qo‘yib, intruziv bog‘langan ro‘yxatga osadilar; to‘xtatish, uyg‘otish va bekor qilishda xotira ajratilmaydi; bitta qiymatli kanal esa faqat bitta umumiy holat uchun `Rc` ajratadi. Resurslar bo‘shatilganda egalik to‘g‘ridan-to‘g‘ri navbat boshiga o‘tkaziladi: bu na thundering herd holatini keltirib chiqaradi, na uyg‘otishni yo‘qotadi.

## Dizayn jihatlari

- Bekor qilish xavfsizligi: `select` yoki timeout kutayotgan Future’ni tashlab yuborganda zanjirdan aniq olib tashlanadi; egalikni allaqachon olgan kutuvchi resursni qaytarib beradi va keyingi kutuvchilarni uyg‘otishni davom ettiradi.
- Yozuvchi ustunligi: o‘qish-yozish qulfi navbati bo‘sh bo‘lmasa, yangi o‘quvchilar endi navbatga aralashmaydi, bu doimiy o‘quvchilar oqimining yozuvchini och qoldirishini oldini oladi.
- Qismiy to‘ldirish: semaforning bir marta bo‘shatilishi navbat boshidagi kutuvchining qismiy so‘rovlarini avval qondirishi mumkin, qolgan ruxsatlar keyingi bosqichga qoldiriladi; tartib ham, ruxsatlar ham yo‘qolmaydi.
- Kechiktirilgan bufer: ko‘p ishlab chiqaruvchi, bitta iste’molchi kanali faqat birinchi yuborishda ajratiladi, so‘ralgan sig‘imgacha o‘sadi va uzoq vaqt kam band bo‘lgach avtomatik ravishda qisqaradi.

## Fayl tuzilmasi

| Fayl                    | Mazmun                                                                                 |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Krate darajasidagi umumiy tavsif, ochiq eksportlar va umumiy kutish tugunlari.         |
| `src/error.rs`          | Qulflash, ruxsat va kanal xatolarining turlari.                                        |
| `src/mutex.rs`          | Mutex, mutex qo‘riqchisi va kutish Future’i.                                           |
| `src/rwlock.rs`         | O‘qish-yozish qulfi, o‘qish qo‘riqchisi, yozish qo‘riqchisi va ikkita kutish Future’i. |
| `src/sem.rs`            | Sanoqli semafor, ruxsat ijarasi va kutish Future’i.                                    |
| `src/notify.rs`         | Bir martalik va broadcast bildirishnomalar.                                            |
| `src/oneshot.rs`        | Bitta qiymatli kanal.                                                                  |
| `src/mpsc.rs`           | Chegaralangan ko‘p ishlab chiqaruvchi, bitta iste’molchi kanali.                       |
| `examples/sync_core.rs` | Barcha olti turdagi primitivni bir yadroli kontekstda ishga tushiruvchi namoyish.      |

## Foydalanish va interfeys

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

Namoyish deterministik bir yadroli muhitda ishlaydi va chiqishi quyidagicha: `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfeys

### Mutex

`Mutex<T>` `new`, `try_lock`, `lock`, `is_locked`, `get_mut` va `into_inner` metodlarini taqdim etadi. `lock` `MutexLockFut` ni qaytaradi; kutuvchilar FIFO bo‘yicha navbatga turadi; `MutexGuard` `Deref` va `DerefMut` ni amalga oshiradi hamda yo‘q qilinayotganda qulfni navbat boshiga topshiradi. `Mutex` yana `Default`, `From<T>` va `Debug` ni ham amalga oshiradi.

### O‘qish-yozish qulfi

`RwLock<T>` `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` va `into_inner` metodlarini taqdim etadi. `RwLockReadFut` va `RwLockWriteFut` mos ravishda `RwLockReadGuard` va `RwLockWriteGuard` ni hosil qiladi. Navbat bo‘sh bo‘lmaganda yangi o‘quvchilar endi navbatga aralashmaydi; yozish qulfi bo‘shatilganda navbat boshidagi ketma-ket o‘quvchilarni bir vaqtning o‘zida o‘tkazadi.

### Semafor

`Semaphore::new` semafor yaratadi, ruxsatlarning yuqori chegarasi `MAX_PERMIT`. `acquire(n)` `AcquireFut` ni qaytaradi, kutuvchilar FIFO bo‘yicha oladilar; `try_acquire(n)` darhol `SemaphorePermit` yoki `TryAcquireError` ni qaytaradi. `add_permit`, `forget_permit`, `available_permit`, `is_closed` va `close` ruxsatlar soni hamda yopilish holatini boshqaradi. `SemaphorePermit` `cnt`, `forget`, `split` va `merge` ni taqdim etadi; yo‘q qilinayotganda ruxsatni avtomatik qaytaradi.

### Bildirishnoma

`Notify` `new`, `notified`, `notify_one` va `notify_waiter_li` ni taqdim etadi. `notify_one` navbat boshidagi kutuvchini uyg‘otadi; kutuvchilar bo‘lmasa, bitta ruxsatni saqlab qo‘yadi. `notify_waiter_li` chaqiruv paytida navbatga turgan kutuvchilarni broadcast orqali uyg‘otadi. `Notified` `Future<Output = ()>` ni amalga oshiradi; `enable` uyg‘otuvchi (waker) taqdim etmasdan oldindan ro‘yxatdan o‘tish imkonini beradi.

### Bitta qiymatli kanal

`oneshot::channel::<T>()` `(Sender<T>, Receiver<T>)` ni qaytaradi. `Sender::send` o‘zini iste’mol qilib, yagona qiymatni yozadi; `is_closed` va `closed` qabul qiluvchi tomonning yopilganligini tekshiradi yoki kutadi. `Receiver` ning o‘zi `Future<Output = Result<T, RecvError>>` bo‘lib, `try_recv` va `close` sinxron yo‘lni tashkil qiladi.

### Ko‘p ishlab chiqaruvchi, bitta iste’molchi kanali

`mpsc::channel::<T>(cap)` klonlanadigan `Sender<T>` va yagona `Receiver<T>` ni qaytaradi; `cap` noldan katta bo‘lishi shart.

`Sender` `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` va `max_capacity` ni taqdim etadi. Bufer faqat birinchi yuborishda ajratiladi va ehtiyojga ko‘ra `cap` gacha o‘sadi; slotlar tugaganda `send` `SendFut` ni qaytaradi va yuboruvchini FIFO bo‘yicha to‘xtatib qo‘yadi.

`Receiver` `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` va `max_capacity` ni taqdim etadi. `recv_many(out, limit)` bir martada ko‘pi bilan `limit` ta qiymatni ko‘chiradi va ularning sonini qaytaradi; `0` qaytarilishi kanal yopilgan va bo‘shatilganligini yoki `limit` ning o‘zi nolga tengligini bildiradi. `close` yangi qiymatlarni qabul qilishni to‘xtatadi va bloklangan yuboruvchilarni `SendError` bilan uyg‘otadi.

### Xatolar

`TryLockError::WouldBlock` bloklanmaydigan qulflash muvaffaqiyatsizligini bildiradi. `TryAcquireError` `Closed` va `NoPermit` ni farqlaydi; `ClosedError` semafor yopilganligini bildiradi. `TryRecvError` `Empty` va `Closed` ni farqlaydi; `RecvError` bitta qiymatli kanal yopilganligini bildiradi. `SendError<T>` va `TrySendError<T>` yuborilmagan qiymatni saqlab qoladi; ikkinchisi `Full` va `Closed` ni farqlaydi hamda `into_inner` ni taqdim etadi.
