[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitives de synchronisation mono-noyau de hio, couvrant les mutex, les verrous de lecture/écriture, les sémaphores, les notifications et deux types de canaux.

Dans le runtime, chaque thread système d'exploitation est dédié à un cœur d'exécution ; les primitives ne sont jamais partagées entre threads, de sorte que l'intégralité de l'état est portée par des cellules ordinaires et qu'aucune instruction atomique ne figure sur les chemins chauds. Les attenteurs des mutex, des verrous de lecture/écriture, des sémaphores, des notifications et des canaux multi-producteurs placent leurs nœuds sur la pile de l'appelant et les insèrent dans une liste chaînée intrusive ; la suspension, la reprise et l'annulation n'effectuent aucune allocation. Le canal à valeur unique ne réserve un `Rc` que pour un seul état partagé. La libération des ressources transfère la propriété directement au premier élément de la file, sans effet de foule ni perte de réveil.

## Points de conception

- Sécurité de l'annulation : `select` ou le dépassement de délai abandonnent le Future attendu en le retirant précisément de la liste ; un attenteur qui a obtenu la propriété restitue les ressources et continue de réveiller les attenteurs suivants.
- Priorité aux écritures : dès que la file du verrou de lecture/écriture est non vide, les nouveaux lecteurs n'ont plus la priorité, évitant qu'un flux continu de lectures n'affame les écrivains.
- Remplissage partiel : une libération du sémaphore peut d'abord satisfaire partiellement la demande du premier attenteur de la file ; les permis restants sont réservés au tour suivant, sans perte d'ordre ni de permis.
- Tampon différé : le canal multi-producteurs mono-consommateur n'est alloué qu'au premier envoi, grandit jusqu'à la capacité demandée, puis se rétracte automatiquement après une période d'utilisation faible.

## Organisation des fichiers

| Fichier                 | Contenu                                                                                   |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Vue d'ensemble du paquet, exports publics et nœud d'attente partagé.                      |
| `src/error.rs`          | Types d'erreur pour le verrouillage, les permis et les canaux.                            |
| `src/mutex.rs`          | Mutex, garde de mutex et Future d'attente.                                                |
| `src/rwlock.rs`         | Verrou de lecture/écriture, garde de lecture, garde d'écriture et deux Futures d'attente. |
| `src/sem.rs`            | Sémaphore compteur, bail de permis et Future d'attente.                                   |
| `src/notify.rs`         | Notifications ponctuelles et en diffusion.                                                |
| `src/oneshot.rs`        | Canal à valeur unique.                                                                    |
| `src/mpsc.rs`           | Canal borné multi-producteurs mono-consommateur.                                          |
| `examples/sync_core.rs` | Démonstration exécutant les six primitives sur un contexte mono-noyau.                    |

## Utilisation et interface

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

La démonstration s'exécute sur un noyau déterministe et produit la sortie `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` propose `new`, `try_lock`, `lock`, `is_locked`, `get_mut` et `into_inner`. `lock` renvoie un `MutexLockFut` ; les attenteurs sont mis en file FIFO. `MutexGuard` implémente `Deref` et `DerefMut` ; lors de sa destruction, il transmet le verrou au premier élément de la file. `Mutex` implémente également `Default`, `From<T>` et `Debug`.

### Verrou de lecture/écriture

`RwLock<T>` propose `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` et `into_inner`. `RwLockReadFut` et `RwLockWriteFut` produisent respectivement un `RwLockReadGuard` et un `RwLockWriteGuard`. Lorsque la file est non vide, les nouveaux lecteurs n'ont plus la priorité ; à la libération du verrou d'écriture, les lecteurs consécutifs en tête de file sont relâchés d'un coup.

### Sémaphore

`Semaphore::new` crée le sémaphore, la limite de permis étant `MAX_PERMIT`. `acquire(n)` renvoie un `AcquireFut` ; les attenteurs acquièrent selon le FIFO. `try_acquire(n)` renvoie immédiatement un `SemaphorePermit` ou un `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` et `close` gèrent le nombre de permis et l'état de fermeture. `SemaphorePermit` fournit `cnt`, `forget`, `split` et `merge` ; les permis sont rendus automatiquement lors de la destruction.

### Notification

`Notify` propose `new`, `notified`, `notify_one` et `notify_waiter_li`. `notify_one` réveille le premier attenteur de la file ; s'il n'y a pas d'attenteur, une permission est stockée pour le prochain réveil. `notify_waiter_li` diffuse le réveil à tous les attenteurs déjà en file au moment de l'appel. `Notified` implémente `Future<Output = ()>` ; `enable` permet de s'enregistrer à l'avance sans fournir de réveilleur.

### Canal à valeur unique

`oneshot::channel::<T>()` renvoie `(Sender<T>, Receiver<T>)`. `Sender::send` se consomme et écrit la valeur unique ; `is_closed` et `closed` interrogent ou attendent la fermeture du côté récepteur. `Receiver` est lui-même `Future<Output = Result<T, RecvError>>` ; `try_recv` et `close` constituent le chemin synchrone.

### Canal multi-producteurs mono-consommateur

`mpsc::channel::<T>(cap)` renvoie un `Sender<T>` clonable et un `Receiver<T>` unique ; `cap` doit être strictement positif.

`Sender` propose `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` et `max_capacity`. Le tampon n'est alloué qu'au premier envoi et grandit au besoin jusqu'à `cap` ; quand les slots sont épuisés, `send` renvoie un `SendFut` qui met le producteur en attente selon le FIFO.

`Receiver` propose `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` et `max_capacity`. `recv_many(out, limit)` transfère au plus `limit` valeurs en une opération et renvoie le nombre ; un renvoi de `0` indique que le canal est fermé et vidangé, ou que `limit` est nul. `close` cesse d'accepter de nouvelles valeurs et réveille les producteurs bloqués via `SendError`.

### Erreurs

`TryLockError::WouldBlock` signale l'échec d'un verrouillage non bloquant. `TryAcquireError` distingue `Closed` de `NoPermit` ; `ClosedError` indique que le sémaphore est fermé. `TryRecvError` distingue `Empty` de `Closed` ; `RecvError` indique que le canal à valeur unique est fermé. `SendError<T>` et `TrySendError<T>` conservent la valeur non acheminée ; ce dernier distingue `Full` de `Closed` et fournit `into_inner`.
