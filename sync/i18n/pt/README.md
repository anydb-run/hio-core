[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Primitivas de sincronização de núcleo único do hio, abrangendo mutex, lock de leitura-escrita, semáforos, notificações e dois tipos de canal.

Em tempo de execução, cada thread do sistema operacional ocupa um núcleo de execução exclusivo; as primitivas nunca são compartilhadas entre threads, portanto todo o estado é mantido em células comuns, sem instruções atômicas no caminho quente. Os expectantes de mutex, lock de leitura-escrita, semáforos, notificações e canais multiprodutor colocam os nós na pilha do chamador e os enfileiram em listas encadeadas invasivas; suspender, despertar e cancelar não alocam memória. O canal de valor único aloca `Rc` apenas para um estado compartilhado. Ao liberar recursos, a posse é transferida diretamente para o primeiro da fila, sem thundering herd e sem perder despertos.

## Pontos de projeto

- Segurança em cancelamento: ao descartar um Future em espera com `select` ou timeout, a remoção da lista é exata; um expectante que já obteve a posse devolve o recurso e continua a despertar os expectantes seguintes.
- Prioridade de escrita: uma vez que a fila do lock de leitura-escrita não está vazia, novos leitores não avançam, evitando que um fluxo contínuo de leitores deixe escritores famintos.
- Preenchimento parcial: uma liberação de semáforo pode primeiro satisfazer parte da solicitação do primeiro expectante na fila; as permissas restantes são reservadas para a próxima rodada, sem perder ordem nem permissas.
- Alocação preguiçosa: o canal multiprodutor monocolocador só aloca no primeiro envio, cresce até a capacidade solicitada e contrai automaticamente após uso prolongado com baixa ocupação.

## Layout dos ficheiros

| Ficheiro                | Conteúdo                                                                              |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Visão geral do pacote, exports públicos e nó de espera compartilhado.                 |
| `src/error.rs`          | Tipos de erro de lock, permissas e canais.                                            |
| `src/mutex.rs`          | Mutex, guard de mutex e Future de espera.                                             |
| `src/rwlock.rs`         | Lock de leitura-escrita, guard de leitura, guard de escrita e dois Futures de espera. |
| `src/sem.rs`            | Semáforo contável, lease de permissa e Future de espera.                              |
| `src/notify.rs`         | Notificação única e por broadcast.                                                    |
| `src/oneshot.rs`        | Canal de valor único.                                                                 |
| `src/mpsc.rs`           | Canal multiprodutor monocolocador com limite.                                         |
| `examples/sync_core.rs` | Demonstração executando todas as seis primitivas num contexto de núcleo único.        |

## Uso e interface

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

A demonstração é executada num núcleo único determinístico, com saída `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Interface

### Mutex

`Mutex<T>` fornece `new`, `try_lock`, `lock`, `is_locked`, `get_mut` e `into_inner`. `lock` retorna `MutexLockFut`; os expectantes enfileiram em FIFO. `MutexGuard` implementa `Deref` e `DerefMut`, transferindo o lock para o primeiro da fila ao ser destruído. `Mutex` também implementa `Default`, `From<T>` e `Debug`.

### Lock de leitura-escrita

`RwLock<T>` fornece `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` e `into_inner`. `RwLockReadFut` e `RwLockWriteFut` produzem respectivamente `RwLockReadGuard` e `RwLockWriteGuard`. Quando a fila não está vazia, novos leitores não avançam; ao liberar o lock de escrita, são liberados em bloco os leitores contíguos no topo da fila.

### Semáforo

`Semaphore::new` cria o semáforo, com limite de permissas `MAX_PERMIT`. `acquire(n)` retorna `AcquireFut`; os expectantes adquirem em FIFO. `try_acquire(n)` retorna imediatamente `SemaphorePermit` ou `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` e `close` gerenciam a quantidade de permissas e o estado de encerramento. `SemaphorePermit` fornece `cnt`, `forget`, `split` e `merge`, devolvendo permissas automaticamente ao ser destruído.

### Notificação

`Notify` fornece `new`, `notified`, `notify_one` e `notify_waiter_li`. `notify_one` desperta o primeiro expectante; na ausência de expectantes, armazena a próxima permissão. `notify_waiter_li` desperta por broadcast os expectantes já enfileirados no momento da chamada. `Notified` implementa `Future<Output = ()>`; `enable` permite pré-registro sem fornecedor de despertar.

### Canal de valor único

`oneshot::channel::<T>()` retorna `(Sender<T>, Receiver<T>)`. `Sender::send` consome a si mesmo e grava o único valor; `is_closed` e `closed` consultam ou esperam o encerramento do receptor. `Receiver` em si é `Future<Output = Result<T, RecvError>>`; `try_recv` e `close` constituem o caminho síncrono.

### Canal multiprodutor monocolocador

`mpsc::channel::<T>(cap)` retorna um `Sender<T>` clonável e um `Receiver<T>` único; `cap` deve ser maior que zero.

`Sender` fornece `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. O buffer só é alocado no primeiro envio e cresce sob demanda até `cap`; quando os slots se esgotam, `send` retorna `SendFut`, suspendendo o remetente em FIFO.

`Receiver` fornece `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` e `max_capacity`. `recv_many(out, limit)` transporta até `limit` valores de uma vez e retorna a quantidade; `0` indica que o canal foi encerrado e esvaziado, ou que `limit` é zero. `close` interrompe a recepção de novos valores e desperta remetentes bloqueados com `SendError`.

### Erros

`TryLockError::WouldBlock` indica falha em lock não bloqueante. `TryAcquireError` distingue `Closed` de `NoPermit`; `ClosedError` indica semáforo encerrado. `TryRecvError` distingue `Empty` de `Closed`; `RecvError` indica canal de valor único encerrado. `SendError<T>` e `TrySendError<T>` retêm o valor não enviado; o último distingue `Full` de `Closed` e fornece `into_inner`.
