[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitivas de sincronización de mononúcleo de hio, que abarcan mutex, lock de lectura-escritura, semáforos, notificaciones y dos tipos de canal.

En el runtime, cada hilo del sistema operativo posee un núcleo de ejecución exclusivo; las primitivas nunca se comparten entre hilos, de modo que todo el estado recae en celdas ordinarias y la ruta crítica carece de instrucciones atómicas. Los esperantes de mutex, lock de lectura-escritura, semáforos, notificaciones y canales multiproductor ubican sus nodos en la pila del llamador e insertan en una lista intrusiva; suspender, reanudar y cancelar no asignan memoria. El canal de valor único solo asigna un `Rc` para el estado compartido. Al liberar recursos, la propiedad se transfiere directamente al cabecero de la cola, sin estampida ni pérdida de reanudaciones.

## Puntos de diseño

- Seguridad ante cancelación: cuando `select` o un tiempo de espera descarta un Future en espera, el nodo se extrae con precisión; el esperante que ya obtuvo la propiedad devuelve el recurso y continúa reanudando a los esperantes siguientes.
- Prioridad de escritura: en cuanto la cola del lock de lectura-escritura no está vacía, los nuevos lectores ya no se intercalan, evitando que un flujo continuo de lectores deje hambriento al escritor.
- Relleno parcial: una única liberación de un semáforo puede satisfacer en parte la solicitud del esperante cabecero; las licencias restantes se reservan para el siguiente turno, sin pérdida de orden ni de licencias.
- Asignación diferida: el canal multiproductor con consumidor único no se asigna hasta el primer envío; crece hasta la capacidad solicitada y, tras un periodo de baja ocupación, se contrae automáticamente.

## Estructura de archivos

| Archivo                 | Contenido                                                                                  |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Resumen a nivel de paquete, exportaciones públicas y nodo de espera compartido.            |
| `src/error.rs`          | Tipos de error de bloqueo, licencias y canales.                                            |
| `src/mutex.rs`          | Mutex, guarda de mutex y Future de espera.                                                 |
| `src/rwlock.rs`         | Lock de lectura-escritura, guarda de lectura, guarda de escritura y dos Futures de espera. |
| `src/sem.rs`            | Semáforo por conteo, arrendamiento de licencias y Future de espera.                        |
| `src/notify.rs`         | Notificación única y de difusión.                                                          |
| `src/oneshot.rs`        | Canal de valor único.                                                                      |
| `src/mpsc.rs`           | Canal acotado multiproductor con consumidor único.                                         |
| `examples/sync_core.rs` | Demostración que ejecuta las seis primitivas en un contexto de mononúcleo.                 |

## Uso e interfaces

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

La demostración se ejecuta en un mononúcleo determinista y produce la salida `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interfaces

### Mutex

`Mutex<T>` ofrece `new`, `try_lock`, `lock`, `is_locked`, `get_mut` e `into_inner`. `lock` devuelve `MutexLockFut`; los esperantes se ordenan en FIFO. `MutexGuard` implementa `Deref` y `DerefMut`, y al destruirse transfiere el mutex al cabecero de la cola. `Mutex` también implementa `Default`, `From<T>` y `Debug`.

### Lock de lectura-escritura

`RwLock<T>` ofrece `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` e `into_inner`. `RwLockReadFut` y `RwLockWriteFut` producen `RwLockReadGuard` y `RwLockWriteGuard` respectivamente. Cuando la cola no está vacía, los nuevos lectores ya no se intercalan; al liberar el lock de escritura se liberan de una vez los lectores consecutivos del cabecero.

### Semáforo

`Semaphore::new` crea un semáforo cuyo límite de licencias es `MAX_PERMIT`. `acquire(n)` devuelve `AcquireFut` y los esperantes adquieren en FIFO; `try_acquire(n)` devuelve de inmediato `SemaphorePermit` o `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` y `close` gestionan la cantidad de licencias y el estado de cierre. `SemaphorePermit` ofrece `cnt`, `forget`, `split` y `merge`; al destruirse devuelve las licencias automáticamente.

### Notificación

`Notify` ofrece `new`, `notified`, `notify_one` y `notify_waiter_li`. `notify_one` reanuda al esperante cabecero; si no hay esperantes, almacena una licencia para la siguiente llamada. `notify_waiter_li` realiza una reanudación por difusión de todos los esperantes ya en cola en el momento de la llamada. `Notified` implementa `Future<Output = ()>`; `enable` permite registrar anticipadamente sin proporcionar un reanudador.

### Canal de valor único

`oneshot::channel::<T>()` devuelve `(Sender<T>, Receiver<T>)`. `Sender::send` consume al propio emisor y escribe el único valor; `is_closed` y `closed` consultan o esperan el cierre del receptor. `Receiver` es en sí un `Future<Output = Result<T, RecvError>>`; `try_recv` y `close` constituyen la ruta síncrona.

### Canal multiproductor con consumidor único

`mpsc::channel::<T>(cap)` devuelve un `Sender<T>` clonable y un `Receiver<T>` único; `cap` debe ser mayor que cero.

`Sender` ofrece `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` y `max_capacity`. El búfer solo se asigna en el primer envío y crece hasta `cap` según la demanda; cuando se agotan los huecos, `send` devuelve `SendFut` y suspende al emisor en FIFO.

`Receiver` ofrece `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` y `max_capacity`. `recv_many(out, limit)` transfiere hasta `limit` valores de una vez y devuelve la cantidad; un retorno de `0` indica que el canal está cerrado y vacío, o que `limit` es cero. `close` deja de aceptar nuevos valores y reanuda a los emisores bloqueados con `SendError`.

### Errores

`TryLockError::WouldBlock` indica un fallo de bloqueo no bloqueante. `TryAcquireError` distingue `Closed` de `NoPermit`; `ClosedError` indica que el semáforo está cerrado. `TryRecvError` distingue `Empty` de `Closed`; `RecvError` indica que el canal de valor único está cerrado. `SendError<T>` y `TrySendError<T>` conservan el valor no enviado; este último distingue `Full` de `Closed` y ofrece `into_inner`.
