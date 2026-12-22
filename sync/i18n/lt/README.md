[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio vieno branduolio sinchronizavimo primityvai, apimantys mutex, skaitymo/rašymo užraktą, semaforą, pranešimus ir dviejų rūšių kanalus.

Vykdymo metu kiekviena operacinės sistemos gija išimtinai valdo vieną vykdymo branduolį; primityvai niekada nesidalijami tarp gijų, todėl visą būseną saugo paprastos ląstelės, o karštajame kelyje nėra atominių instrukcijų. Mutex, skaitymo/rašymo užrakto, semaforo, pranešimų ir daugelio gamintojų kanalo laukiantieji deda mazgus į kviečiančiosios pusės steką ir įtraukia juos į intruzyvųjį susietąjį sąrašą; sustabdymas, pažadinimas ir atšaukimas neskiria atminties; vienos reikšmės kanalas skiria `Rc` tik vienai bendrai būsenai. Atlaisvinant išteklius, nuosavybė tiesiogiai perduodama eilės priekiui, taip nei sukeliamas „bandos“ pažadinimo efektas, nei prarandamas pažadinimas.

## Pagrindiniai projektavimo aspektai

- Atšaukimo saugumas: kai `select` arba laiko limitas atmeta laukiančią Future, tiksliai pašalinama iš sąrašo; jau nuosavybę gavęs laukiantysis grąžins išteklių ir toliau žadins paskesnius laukiančiuosius.
- Rašytojų pirmenybė: kai tik skaitymo/rašymo užrakto eilė yra netuščia, nauji skaitytojai nebeįsiterpia, siekiant, kad nuolatinis skaitytojų srautas nebadintų rašytojų.
- Dalinis užpildymas: vienas semaforo atlaisvinimas gali pirmiausia patenkinti dalį eilės priekyje esančio laukiančiojo prašymo; likę leidimai paliekami kitam ratui, tvarka ir leidimai neprarandami.
- Atidėtas buferis: daugelio gamintojų vieno vartotojo kanale buferis skiriamas tik pirmojo siuntimo metu, auga iki prašomos talpos, o po ilgo mažo užimtumo automatiškai susitraukia.

## Failų išdėstymas

| Failas                  | Turinys                                                                               |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paketo apžvalga, viešieji eksportai ir bendri laukimo mazgai.                         |
| `src/error.rs`          | Užrakinimo, leidimų ir kanalų klaidų tipai.                                           |
| `src/mutex.rs`          | Mutex, mutex apsauga ir laukianti Future.                                             |
| `src/rwlock.rs`         | Skaitymo/rašymo užraktas, skaitymo apsauga, rašymo apsauga ir dvi laukiančios Future. |
| `src/sem.rs`            | Skaičiuojamasis semaforas, leidimų nuoma ir laukianti Future.                         |
| `src/notify.rs`         | Vienkartiniai ir transliuojami pranešimai.                                            |
| `src/oneshot.rs`        | Vienos reikšmės kanalas.                                                              |
| `src/mpsc.rs`           | Riboto dydžio daugelio gamintojų vieno vartotojo kanalas.                             |
| `examples/sync_core.rs` | Demonstracija, paleidžianti visus šešis primityvus vieno branduolio kontekste.        |

## Naudojimas ir sąsaja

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

Demonstracija veikia deterministiniame vieno branduolio režime, o išvestis yra `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Sąsaja

### Mutex

`Mutex<T>` teikia `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ir `into_inner`. `lock` grąžina `MutexLockFut`; laukiantieji rikiuojasi FIFO tvarka; `MutexGuard` įgyvendina `Deref` ir `DerefMut`, o sunaikinimo metu užraktą perduoda eilės priekiui. `Mutex` taip pat įgyvendina `Default`, `From<T>` ir `Debug`.

### Skaitymo/rašymo užraktas

`RwLock<T>` teikia `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ir `into_inner`. `RwLockReadFut` ir `RwLockWriteFut` atitinkamai sukuria `RwLockReadGuard` ir `RwLockWriteGuard`. Kai eilė netuščia, nauji skaitytojai nebeįsiterpia; atlaisvinus rašymo užraktą, vienu kartu įleidžiami visi iš eilės priekyje esantys skaitytojai.

### Semaforas

`Semaphore::new` sukuria semaforą; didžiausias leidimų skaičius yra `MAX_PERMIT`. `acquire(n)` grąžina `AcquireFut`; laukiantieji leidimus gauna FIFO tvarka; `try_acquire(n)` iš karto grąžina `SemaphorePermit` arba `TryAcquireError`. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ir `close` valdo leidimų skaičių ir uždarymo būseną. `SemaphorePermit` teikia `cnt`, `forget`, `split` ir `merge`; sunaikinimo metu leidimas automatiškai grąžinamas.

### Pranešimai

`Notify` teikia `new`, `notified`, `notify_one` ir `notify_waiter_li`. `notify_one` pažadina eilės priekyje esantį laukiantįjį; jei laukiančiųjų nėra, išsaugo vieną leidimą; `notify_waiter_li` transliaciniu būdu pažadina laukiančiuosius, kurie jau buvo eilėje kvietimo metu. `Notified` įgyvendina `Future<Output = ()>`; `enable` leidžia iš anksto užsiregistruoti nepateikus pažadinimo priemonės.

### Vienos reikšmės kanalas

`oneshot::channel::<T>()` grąžina `(Sender<T>, Receiver<T>)`. `Sender::send` sunaudoja save ir įrašo vienintelę reikšmę; `is_closed` ir `closed` tikrina arba laukia, kol imtuvas bus uždarytas. `Receiver` pats yra `Future<Output = Result<T, RecvError>>`; `try_recv` ir `close` sudaro sinchroninį kelią.

### Daugelio gamintojų vieno vartotojo kanalas

`mpsc::channel::<T>(cap)` grąžina klonuojamą `Sender<T>` ir vienintelį `Receiver<T>`; `cap` turi būti didesnis už nulį.

`Sender` teikia `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ir `max_capacity`. Buferis skiriamas tik pirmojo siuntimo metu ir prireikus auga iki `cap`; kai nebelieka laisvų vietų, `send` grąžina `SendFut` ir sustabdo siuntėją FIFO tvarka.

`Receiver` teikia `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ir `max_capacity`. `recv_many(out, limit)` vienu kartu perkelia daugiausia `limit` reikšmių ir grąžina jų skaičių; jei grąžinamas `0`, tai reiškia, kad kanalas uždarytas ir ištuštintas, arba kad pats `limit` yra nulis. `close` sustabdo naujų reikšmių priėmimą ir su `SendError` pažadina užblokuotus siuntėjus.

### Klaidos

`TryLockError::WouldBlock` reiškia nepavykusį neblokuojantį užrakinimą. `TryAcquireError` skiria `Closed` ir `NoPermit`; `ClosedError` reiškia, kad semaforas uždarytas. `TryRecvError` skiria `Empty` ir `Closed`; `RecvError` reiškia, kad vienos reikšmės kanalas uždarytas. `SendError<T>` ir `TrySendError<T>` išsaugo neišsiųstą reikšmę; pastarasis skiria `Full` ir `Closed` bei teikia `into_inner`.
