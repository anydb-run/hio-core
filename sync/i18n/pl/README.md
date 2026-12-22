[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Jednowątkowe prymitywy synchronizacji hio, obejmujące blokady wzajemne, blokady odczytu/zapisu, semafory, powiadomienia oraz dwa rodzaje kanałów.

W czasie wykonania każdy wątek systemowy zajmuje wyłącznie jeden rdzeń wykonania; prymitywy nigdy nie są współdzielone między wątkami, więc cały stan przechowywany jest w zwykłych komórkach, a ścieżki gorące nie zawierają instrukcji atomowych. Czekający na blokady wzajemne, blokady odczytu/zapisu, semafory, powiadomienia i kanały wielu nadawców umieszczają węzły na stosie wywołującego, przyłączone do intruzywnych list łańcuchowych; zawieszanie, budzenie i anulowanie nie wymagają alokacji pamięci; kanał pojedynczej wartości alokuje tylko `Rc` dla jednego współdzielonego stanu. Przy zwolnieniu zasobów własność jest przekazywana bezpośrednio do pierwszego w kolejce — bez efektu stada, bez gubienia budzeń.

## Kluczowe elementy projektowe

- Bezpieczne anulowanie: `select` lub przekroczenie limitu czasu powoduje precyzyjne odłączenie z listy oczekującego Future; oczekujący, który już uzyskał własność, zwraca zasób i kontynuuje budzenie kolejnych oczekujących.
- Priorytet piszących: gdy kolejka blokady odczytu/zapisu nie jest pusta, nowi czytelnicy nie wchodzą z przodu, co zapobiega głodowaniu piszącego przez ciągły strumień czytelników.
- Częściowe wypełnianie: pojedyncze zwolnienie semafora może częściowo zaspokoić prośbę pierwszego oczekującego w kolejce, a pozostałe pozwolenia są zachowane dla następnej rundy — kolejność i pozwolenia nie są tracone.
- Opóźniane buforowanie: kanał wielu nadawców i jednego odbiorcy alokuje bufor dopiero przy pierwszej wysyłce, rozszerzając go do żądanej pojemności; po dłuższym okresie niskiego wykorzystania bufor automatycznie się kurczy.

## Układ plików

| Plik                    | Zawartość                                                                           |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Przegląd poziomu pakietu, publiczne eksporty i współdzielony węzeł oczekiwania.     |
| `src/error.rs`          | Typy błędów dla blokad, pozwoleń i kanałów.                                         |
| `src/mutex.rs`          | Blokady wzajemne, strażnik blokady wzajemnej i Future oczekiwania.                  |
| `src/rwlock.rs`         | Blokada odczytu/zapisu, strażnik odczytu, strażnik zapisu i dwa Future oczekiwania. |
| `src/sem.rs`            | Semafor liczbowy, wynajem pozwoleń i Future oczekiwania.                            |
| `src/notify.rs`         | Powiadomienie pojedyncze i rozgłoszeniowe.                                          |
| `src/oneshot.rs`        | Kanał pojedynczej wartości.                                                         |
| `src/mpsc.rs`           | Kanał wielu nadawców i jednego odbiorcy o ograniczonej pojemności.                  |
| `examples/sync_core.rs` | Demo uruchamiające wszystkie sześć prymitywów w kontekście jednowątkowym.           |

## Użycie i interfejs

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

Demo jest uruchamiane na deterministycznym rdzeniu jednowątkowym; wynik to `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfejs

### Blokady wzajemne

`Mutex<T>` udostępnia `new`, `try_lock`, `lock`, `is_locked`, `get_mut` i `into_inner`. `lock` zwraca `MutexLockFut`; oczekujący są kolejkowani w FIFO. `MutexGuard` implementuje `Deref` i `DerefMut`; przy wydestrukcji blokada jest przekazywana pierwszemu w kolejce. `Mutex` implementuje również `Default`, `From<T>` i `Debug`.

### Blokady odczytu/zapisu

`RwLock<T>` udostępnia `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` i `into_inner`. `RwLockReadFut` i `RwLockWriteFut` produkują odpowiednio `RwLockReadGuard` i `RwLockWriteGuard`. Gdy kolejka nie jest pusta, nowi czytelnicy nie wchodzą z przodu; przy zwolnieniu blokady zapisu puszcza się zjednorazowo ciąg czytelników z czoła kolejki.

### Semafor

`Semaphore::new` tworzy semafor; górna granica pozwoleń to `MAX_PERMIT`. `acquire(n)` zwraca `AcquireFut`; oczekujący otrzymują pozwolenia w FIFO. `try_acquire(n)` natychmiast zwraca `SemaphorePermit` lub `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` i `close` zarządzają liczbą pozwoleń i stanem zamknięcia. `SemaphorePermit` udostępnia `cnt`, `forget`, `split` i `merge`; przy wydestrukcji pozwolenia są automatycznie zwracane.

### Powiadomienia

`Notify` udostępnia `new`, `notified`, `notify_one` i `notify_waiter_li`. `notify_one` budzi pierwszego oczekującego w kolejce; gdy brak oczekujących, zapisuje jedno pozwolenie na następne wezwanie. `notify_waiter_li` rozgłasza budzenie wszystkich oczekujących, którzy byli w kolejce w momencie wywołania. `Notified` implementuje `Future<Output = ()>`; `enable` pozwala na zarejestrowanie przed dostarczeniem mechanizmu budzenia.

### Kanał pojedynczej wartości

`oneshot::channel::<T>()` zwraca `(Sender<T>, Receiver<T>)`. `Sender::send` konsumuje samą wysyłkę i zapisuje jedyną wartość; `is_closed` i `closed` sprawdzają lub oczekują na zamknięcie po stronie odbiorcy. Sam `Receiver` jest `Future<Output = Result<T, RecvError>>`; `try_recv` i `close` stanowią synchroniczną ścieżkę.

### Kanał wielu nadawców i jednego odbiorcy

`mpsc::channel::<T>(cap)` zwraca klonowalny `Sender<T>` i pojedynczy `Receiver<T>`; `cap` musi być większa od zera.

`Sender` udostępnia `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. Bufor jest alokowany dopiero przy pierwszej wysyłce i rozszerzany do `cap` wedle potrzeb; gdy sloty się wyczerpią, `send` zwraca `SendFut`, zawieszając nadawcę w FIFO.

`Receiver` udostępnia `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` i `max_capacity`. `recv_many(out, limit)` przenosi naraz co najwyżej `limit` wartości i zwraca ich liczbę; zwrócenie `0` oznacza, że kanał został zamknięty i opróżniony, lub że `limit` sama wynosi zero. `close` przerywa przyjmowanie nowych wartości i budzi zablokowane nadawców sygnałem `SendError`.

### Błędy

`TryLockError::WouldBlock` oznacza niepowodzenie synchronicznego pobrania blokady. `TryAcquireError` rozróżnia `Closed` i `NoPermit`; `ClosedError` oznacza zamknięty semafor. `TryRecvError` rozróżnia `Empty` i `Closed`; `RecvError` oznacza zamknięty kanał pojedynczej wartości. `SendError<T>` i `TrySendError<T>` zachowują wartość, której nie udało się wysłać; ten drugi rozróżnia `Full` i `Closed` i udostępnia `into_inner`.
