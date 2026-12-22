[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Single-Core-Synchronisationsprimitiven von hio – Mutexe, Lese-Schreib-Sperren, Semaphore, Benachrichtigungen und zwei Kanaltypen.

Jeder Betriebssystem-Thread besitzt im Runtime exklusiv einen Ausführungskern; die Primitiven werden niemals zwischen Threads geteilt, sodass der gesamte Zustand über gewöhnliche Zellen abgewickelt wird und die Hot-Paths keine atomaren Instruktionen enthalten. Wartende von Mutexen, Lese-Schreib-Sperren, Semaphore, Benachrichtigungen und dem Mehrproduzentenkanal hängen ihre Knoten auf dem Aufrufer-Stack an intrusiven Listen; Suspendierung, Weckung und Abbruch allozieren keinen Speicher. Der Einwert-Kanal alloziert lediglich ein `Rc` für einen einzigen gemeinsamen Zustand. Bei der Ressourcenfreigabe wird die Ownership direkt an den Schlangenkopf übergeben – weder Thundering Herd noch verlorene Weckungen.

## Designmerkmale

- Abbruchsicherheit: Wenn `select` oder ein Timeout ein wartendes Future verwirft, wird exakt abgekoppelt; ein Warteintrag, der bereits die Ownership hält, gibt die Ressource zurück und weckt weiterhin die nachfolgenden Wartenden.
- Schreiberpriorität: Ist die Warteschlange der Lese-Schreib-Sperre nicht leer, drängen neue Leser nicht mehr vor; so wird verhindert, dass ein kontinuierlicher Leserstrom den Schreiber verhungern lässt.
- Partielle Erfüllung: Eine Semaphore-Freigabe kann zunächst einen Teilantrag des Schlangenkopfes bedienen; die übrigen Permits bleiben für die nächste Runde vorbehalten – weder die Reihenfolge noch die Permitanzahl gehen verloren.
- Lazy-Buffering: Der Mehrproduzenten-Einverbraucher-Kanal wird erst beim ersten Senden alloziert, wächst nach Bedarf bis zur angeforderten Kapazität und schrumpft nach längerem Niedrigauslastungsstadium automatisch.

## Dateistruktur

| Datei                   | Inhalt                                                                 |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paketüberblick, öffentliche Exports und gemeinsame Warte-Knoten.       |
| `src/error.rs`          | Fehlertypen für Sperren, Permits und Kanäle.                           |
| `src/mutex.rs`          | Mutex, Mutex-Guard und Warte-Future.                                   |
| `src/rwlock.rs`         | Lese-Schreib-Sperre, Lese-Guard, Schreib-Guard und zwei Warte-Futures. |
| `src/sem.rs`            | Zählende Semaphore, Permit-Lease und Warte-Future.                     |
| `src/notify.rs`         | Einmalige und Broadcast-Benachrichtigungen.                            |
| `src/oneshot.rs`        | Einwert-Kanal.                                                         |
| `src/mpsc.rs`           | Begrenzter Mehrproduzenten-Einverbraucher-Kanal.                       |
| `examples/sync_core.rs` | Demo, die alle sechs Primitiven in einem Single-Core-Kontext ausführt. |

## Verwendung und Schnittstelle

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

Die Demo läuft auf einem deterministischen Single-Core-Setup; die Ausgabe lautet `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Schnittstelle

### Mutex

`Mutex<T>` bietet `new`, `try_lock`, `lock`, `is_locked`, `get_mut` und `into_inner`. `lock` liefert `MutexLockFut`; Wartende werden FIFO eingereiht. `MutexGuard` implementiert `Deref` und `DerefMut`; bei der Destruktion wird die Sperre an den Schlangenkopf übergeben. `Mutex` implementiert zusätzlich `Default`, `From<T>` und `Debug`.

### Lese-Schreib-Sperre

`RwLock<T>` bietet `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` und `into_inner`. `RwLockReadFut` und `RwLockWriteFut` liefern jeweils `RwLockReadGuard` bzw. `RwLockWriteGuard`. Ist die Warteschlange nicht leer, drängen neue Leser nicht mehr vor; bei der Freigabe der Schreibsperre werden die am Schlangenkopf aufeinanderfolgenden Leser auf einmal freigelassen.

### Semaphore

`Semaphore::new` erstellt die Semaphore; die Permit-Obergrenze beträgt `MAX_PERMIT`. `acquire(n)` liefert `AcquireFut`; Wartende werden FIFO bedient. `try_acquire(n)` gibt sofort `SemaphorePermit` oder `TryAcquireError` zurück. `add_permit`, `forget_permit`, `available_permit`, `is_closed` und `close` verwalten die Permitanzahl und den Schließzustand. `SemaphorePermit` bietet `cnt`, `forget`, `split` und `merge`; bei der Destruktion werden die Permits automatisch zurückgegeben.

### Benachrichtigung

`Notify` bietet `new`, `notified`, `notify_one` und `notify_waiter_li`. `notify_one` weckt den Schlangenkopf-Wartenden; bei keinem Wartenden wird eine Einzel-Permit für die nächste Weckung gespeichert. `notify_waiter_li` sendet einen Broadcast an alle Wartenden, die zum Aufrufzeitpunkt bereits eingereiht sind. `Notified` implementiert `Future<Output = ()>`; mit `enable` lässt sich ein Eintrag vorab registrieren, ohne einen Waker zur Verfügung zu stellen.

### Einwert-Kanal

`oneshot::channel::<T>()` liefert `(Sender<T>, Receiver<T>)`. `Sender::send` konsumiert die Instanz und schreibt den einzigen Wert; `is_closed` und `closed` prüfen bzw. warten auf die Schließung der Empfängerseite. `Receiver` selbst ist `Future<Output = Result<T, RecvError>>`; `try_recv` und `close` bilden den synchronen Pfad.

### Mehrproduzenten-Einverbraucher-Kanal

`mpsc::channel::<T>(cap)` liefert einen klonbaren `Sender<T>` und einen eindeutigen `Receiver<T>`; `cap` muss größer als null sein.

`Sender` bietet `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` und `max_capacity`. Der Puffer wird erst beim ersten Senden alloziert und wächst nach Bedarf bis `cap`; sind die Slots erschöpft, liefert `send` `SendFut` und suspendiert die Sender FIFO-weise.

`Receiver` bietet `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` und `max_capacity`. `recv_many(out, limit)` transportiert in einem Aufruf bis zu `limit` Werte und gibt deren Anzahl zurück; ein Rückgabewert von `0` bedeutet, dass der Kanal geschlossen und entleert ist oder `limit` selbst null beträgt. `close` stoppt den Empfang neuer Werte und weckt blockierte Sender mit `SendError`.

### Fehler

`TryLockError::WouldBlock` signalisiert einen fehlgeschlagenen nicht-blockierenden Lock-Versuch. `TryAcquireError` unterscheidet `Closed` und `NoPermit`; `ClosedError` kennzeichnet eine geschlossene Semaphore. `TryRecvError` unterscheidet `Empty` und `Closed`; `RecvError` signalisiert einen geschlossenen Einwert-Kanal. `SendError<T>` und `TrySendError<T>` behalten den nicht gesendeten Wert; Letzterer unterscheidet `Full` und `Closed` und stellt `into_inner` bereit.
