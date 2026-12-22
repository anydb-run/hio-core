[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

Synchronizační prvoznaky jednojádrového režimu knihovny hio – mutex, čtenářsko-zapisovačský zámeček, semafory, notifikace a dva typy kanálů.

V runtimeu má každé vlákn operačního systému k výhradě jedno výkonnostní jádro a prvoznaky se nikdy nesdílejí mezi vlákny, proto veškerý stav nese běžná buňka a horká cesta neobsahuje žádné atomární instrukce. Čekající mutexu, čtenářsko-zapisovačského zámečku, semaforu, notifikace i kanálu s více výrobci umísťují uzly na zásobník volajícího a navazují je do invazivního seznamu; suspendace, probuzení i zrušení neallokují žádnou paměť. Jednohodnotový kanál alokuje `Rc` pouze pro jeden sdílený stav. Při uvolnění zdroje se vlastnictví předá přímo prvnímu čekajícímu v řadě – bez efektu hejna ani ztráty probuzení.

## Klíčové designové body

- Bezpečnost zrušení: při zahození čekajícího Future přes `select` nebo časový limit se přesně odpojí ze seznamu; čekající, který již získal vlastnictví, zdroj vrátí a pokračuje v probouzení následných čekajících.
- Priorita zapisovatele: jakmile je fronta čtenářsko-zapisovačského zámečku nenulová, noví čteníci se již do fronty netěsnají, aby se předešlo hladovění zapisovatele trvalým proudem čteniců.
- Částečné doplnění: jediné uvolnění semaforu může nejprve uspokojit jen část požadavku prvního čekajícího v řadě, zbývající povolení se ponechají pro další kolo; pořadí i povolení se neztratí.
- Odložená alokace bufru: kanál s více výrobci a jedním spotřebitelem se alokuje až při prvním odeslání, roste až po požadovanou kapacitu a po delší době nízkého využití se automaticky zmenšuje.

## Uspořádání souborů

| Soubor                  | Obsah                                                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Přehled balíčku, veřejné exporty a sdílený čekací uzel.                                     |
| `src/error.rs`          | Chybové typy pro zamknutí, povolení a kanály.                                               |
| `src/mutex.rs`          | Mutex, strážce mutexu a čekající Future.                                                    |
| `src/rwlock.rs`         | Čtenářsko-zapisovačský zámeček, čtecký strážce, zapisovačský strážce a dva čekající Future. |
| `src/sem.rs`            | Počítací semafor, nájem povolení a čekající Future.                                         |
| `src/notify.rs`         | Jednorázová a rozšířená notifikace.                                                         |
| `src/oneshot.rs`        | Jednohodnotový kanál.                                                                       |
| `src/mpsc.rs`           | Omezený kanál s více výrobci a jedním spotřebitelem.                                        |
| `examples/sync_core.rs` | Ukázka běhu všech šesti prvoznaků v jednojádrovém kontextu.                                 |

## Použití a rozhraní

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

Ukázka se spouští v deterministickém jednojádrovém režimu, výstup je `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Rozhraní

### Mutex

`Mutex<T>` nabízí `new`, `try_lock`, `lock`, `is_locked`, `get_mut` a `into_inner`. `lock` vrací `MutexLockFut`, čekající se zařazují podle FIFO; `MutexGuard` implementuje `Deref` a `DerefMut`, při zničení předá zámek prvnímu v řadě. `Mutex` navíc implementuje `Default`, `From<T>` a `Debug`.

### Čtenářsko-zapisovačský zámeček

`RwLock<T>` nabízí `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` a `into_inner`. `RwLockReadFut` a `RwLockWriteFut` produkuují respektive `RwLockReadGuard` a `RwLockWriteGuard`. Je-li fronta nenulová, noví čteníci se do ní netěsnají; uvolnění zapisovačského zámečku v jednom okamžiku propustí souvislé čteníci na čele fronty.

### Semafor

`Semaphore::new` vytvoří semafor, horní limit povolení je `MAX_PERMIT`. `acquire(n)` vrací `AcquireFut`, čekající získávají povolení podle FIFO; `try_acquire(n)` okamžitě vrátí `SemaphorePermit` nebo `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` a `close` spravují počet povolení a stav uzavření. `SemaphorePermit` nabízí `cnt`, `forget`, `split` a `merge`, při zničení se povolení automaticky vrátí.

### Notifikace

`Notify` nabízí `new`, `notified`, `notify_one` a `notify_waiter_li`. `notify_one` probudí prvního čekajícího v řadě; nejsou-li čekající, uloží jedno povolení pro příště. `notify_waiter_li` rozešle probuzení všem čekajícím, kteří byli ve frontě v okamžiku volání. `Notified` implementuje `Future<Output = ()>`, `enable` umožňuje předem se zaregistrovat bez poskytnutí probuzejícího.

### Jednohodnotový kanál

`oneshot::channel::<T>()` vrátí `(Sender<T>, Receiver<T>)`. `Sender::send` spotřebuje sebe sama a zapíše jedinou hodnotu; `is_closed` a `closed` dotazují nebo čekají na uzavření přijímače. `Receiver` sám o sobě je `Future<Output = Result<T, RecvError>>`; `try_recv` a `close` tvoří synchronní cestu.

### Kanál s více výrobci a jedním spotřebitelem

`mpsc::channel::<T>(cap)` vrátí klonovatelný `Sender<T>` a jedinečný `Receiver<T>`; `cap` musí být větší než nula.

`Sender` nabízí `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. Bufor se alokuje až při prvním odeslání a dle potřeby roste až po `cap`; když se sloty vyčerpají, `send` vrátí `SendFut` a odesílatele zavěsí podle FIFO.

`Receiver` nabízí `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` a `max_capacity`. `recv_many(out, limit)` v jednom tahu přepraví nejvýše `limit` hodnot a vrátí počet; návrat `0` znamená, že kanál je uzavřen a vyprázdněn, nebo že `limit` je nula. `close` ukončí příjem nových hodnot a zablokované odesílatele probudí chybou `SendError`.

### Chyby

`TryLockError::WouldBlock` označuje selhání neblokujícího zamknutí. `TryAcquireError` rozlišuje `Closed` a `NoPermit`; `ClosedError` označuje, že semafor byl uzavřen. `TryRecvError` rozlišuje `Empty` a `Closed`; `RecvError` označuje uzavření jednohodnotového kanálu. `SendError<T>` a `TrySendError<T>` zachovávají hodnotu, která se nepodařilo odeslat; druhý rozlišuje `Full` a `Closed` a nabízí `into_inner`.
