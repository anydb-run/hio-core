[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitivas de sincronización de núcleo único de hio, que abarcan mutex, candiño de lectura/escritura, semáforo, notificación e dous tipos de canal.

En tempo de execución, cada fío do sistema operativo ocupa en exclusiva un núcleo de execución; as primitivas nunca se comparten entre fíos, polo que todo o estado é xestionado por celdas ordinarias e o camiño crítico non contén instrucións atómicas. Os agardadores do mutex, do candiño de lectura/escritura, do semáforo, da notificación e do canal de múltiples produtores incrustan os nodos na pila do chamador e engádanos a unha lista ligada intrusiva; suspender, activar e cancelar non asignan memoria; o canal de valor único só asigna un `Rc` para un estado compartido. Ao liberar recursos, a propiedade transfírese directamente ao primeiro da cola, sen provocar un efecto de enxame nin perder ningunha activación.

## Puntos de deseño

- Seguridade de cancelación: cando `select` ou un temporizador descarta un Futuro en espera, retírase con precisión da lista; un agardador que xa obtivo a propiedade devolverá o recurso e seguirá a activar os agardadores subsequentes.
- Prioridade de escritura: cando a cola do candiño de lectura/escritura non está baleira, os novos lectores non se interpoñen, evitando que un fluxo continuo de lectores deixe o escritor sen servizo.
- Enche parcial: a liberación dunha vez dun semáforo pode satisfacer primeiro a parte da solicitude do primeiro agardador da cola, e os permisos restantes quedan para a seguinte rolda; nin a orde nin os permisos se perden.
- Búfer retardado: o canal de múltiples produtores con un consumidor só se asigna na primeira transmisión, crece ata a capacidade solicitada e contrae automaticamente despois dun período prolongado de baixa ocupación.

## Disposición de ficheiros

| Ficheiro                | Contido                                                                                      |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Resumo a nivel de paquete, exportacións públicas e nodo de espera compartido.                |
| `src/error.rs`          | Tipos de erro de bloqueo, permisos e canais.                                                 |
| `src/mutex.rs`          | Mutex, garda de mutex e Futuro de espera.                                                    |
| `src/rwlock.rs`         | Candiño de lectura/escritura, garda de lectura, garda de escritura e dous Futuros de espera. |
| `src/sem.rs`            | Semáforo de contaxe, arrendamento de permisos e Futuro de espera.                            |
| `src/notify.rs`         | Notificación única e en difusión.                                                            |
| `src/oneshot.rs`        | Canal de valor único.                                                                        |
| `src/mpsc.rs`           | Canal limitado de múltiples produtores con un consumidor.                                    |
| `examples/sync_core.rs` | Demostración de executar as seis primitivas nun contexto de núcleo único.                    |

## Uso e interfaze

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

A demostración execútase nun núcleo determinista, e a saída é `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfaze

### Mutex

`Mutex<T>` ofrece `new`, `try_lock`, `lock`, `is_locked`, `get_mut` e `into_inner`. `lock` devolve `MutexLockFut`; os agardadores colanse en FIFO; `MutexGuard` implementa `Deref` e `DerefMut` e, ao eliminarse, entrega o candiño ao primeiro da cola. `Mutex` tamén implementa `Default`, `From<T>` e `Debug`.

### Candiño de lectura/escritura

`RwLock<T>` ofrece `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` e `into_inner`. `RwLockReadFut` e `RwLockWriteFut` producen respectivamente `RwLockReadGuard` e `RwLockWriteGuard`. Cando a cola non está baleira, os novos lectores non se interpoñen; ao liberar o candiño de escritura, solta en grupo os lectores consecutivos a partir do primeiro da cola.

### Semáforo

`Semaphore::new` crea un semáforo cun límite de permisos de `MAX_PERMIT`. `acquire(n)` devolve `AcquireFut`; os agardadores obteñen en FIFO; `try_acquire(n)` devolve inmediatamente `SemaphorePermit` ou `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` e `close` xestionan o número de permisos e o estado de peche. `SemaphorePermit` ofrece `cnt`, `forget`, `split` e `merge`; ao eliminarse devolve os permisos automaticamente.

### Notificación

`Notify` ofrece `new`, `notified`, `notify_one` e `notify_waiter_li`. `notify_one` activa o primeiro agardador da cola; se non hai agardadores, garda a activación seguinte; `notify_waiter_li` difunde a activación aos agardadores xa en cola no momento da chamazón. `Notified` implementa `Future<Output = ()>`; `enable` permite rexistrar previamente sen facer referencia a un activador.

### Canal de valor único

`oneshot::channel::<T>()` devolve `(Sender<T>, Receiver<T>)`. `Sender::send` consómese a si mesmo e escribe o valor único; `is_closed` e `closed` consultan ou agardan que o receptor se peche. `Receiver` en si mesmo é `Future<Output = Result<T, RecvError>>`; `try_recv` e `close` constitúen o camiño síncrono.

### Canal de múltiples produtores con un consumidor

`mpsc::channel::<T>(cap)` devolve un `Sender<T>` clonable e un `Receiver<T>` único; `cap` debe ser maior que cero.

`Sender` ofrece `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. O búfer só se asigna na primeira transmisión e crece segundo a demanda ata `cap`; cando se esgotan os slots, `send` devolve `SendFut` e suspende o produtor en FIFO.

`Receiver` ofrece `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. `recv_many(out, limit)` transporta en cada chamada ata `limit` valores e devolve a cantidade; devolver `0` indica que o canal está pechado e baleiro, ou que `limit` é cero. `close` detén a recepción de novos valores e activa aos produtores bloqueados con `SendError`.

### Erros

`TryLockError::WouldBlock` indica que o bloqueo non bloqueante fallou. `TryAcquireError` distingue entre `Closed` e `NoPermit`; `ClosedError` indica que o semáforo está pechado. `TryRecvError` distingue entre `Empty` e `Closed`; `RecvError` indica que o canal de valor único está pechado. `SendError<T>` e `TrySendError<T>` conservan o valor non enviado; este último distingue entre `Full` e `Closed` e ofrece `into_inner`.
