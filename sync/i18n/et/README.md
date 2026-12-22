[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_sync

hio ühetuumalised sünkronisatsiooni primaadid, mis hõlmavad mutuaallukku, lugemiskirjutuslukku, signaali, teavitust ja kahte tüüpi kanaleid.

Aegruumis hoiab iga operatsioonisüsteemi lõin omaette teostustuumat, primaadid ei jagata kunagi lõinade vahel, seetõttu kannab kogu olekut tavalised rakud ja kuumadel rajatel puuduvad atomaarsed juhised. Mutuaallukku, lugemiskirjutuslukku, signaali, teavitust ja mitme tootja kanali ootajad paigutavad sõlme kutseja pille ning riputavad sisse intrusiivse ahelasse; peatamine, äratamine ja tühistamine ei eralda mällu; ühe väärtuse kanal eraldab ainult ühe jagatud oleku jaoks `Rc`. Ressursi vabastamisel antakse omand otse ahela algusesse, nii ei teki massiäratust ega kaota äratamist.

## Disainipunktid

- Tühistamise turvalisus: kui `select` või aegumise korral loobutakse ootavast Future-st, eemaldatakse see täpselt ahelast; ootaja, kes juba saavutas omandi, annab ressursi tagasi ja jätkab edasiste ootajate äratamist.
- Kirjutaja prioriteet: kui lugemiskirjutusluku ootelõik pole tühi, ei lase uus lugija end esile, vältides pidevat lugijate voogu, mis nälgitaks kirjutajat.
- Osaline täitmine: signaali üks vabastus võib esmalt rahuldada ahela algusesse ootaja osalist taotlust, ülejäänud lubadused jäetakse järgmiseks raundiks; järjestus ja lubadused ei kaota.
- Hilinenud pufer: mitme tootja ühe tarbija kanal eraldatakse alles esimesel saatmisel, kasvatakse taotatud mahuni ning pikalt madala kasutusega järgneb automaatne kokkutõmbumine.

## Failide paigutus

| Fail                    | Sisult                                                                       |
| ----------------------- | ----------------------------------------- |
| `src/lib.rs`            | Paki tasandi ülevaade, avalikud eksportid ja jagatud ootussõlm.              |
| `src/error.rs`          | Lukkude, lubaduste ja kanalite veatüübid.                                    |
| `src/mutex.rs`          | Mutuaallukk, mutuaalvalvur ja ootav Future.                                  |
| `src/rwlock.rs`         | Lugemiskirjutuslukk, lugemisvalvur, kirjutusvalvur ja kaks ootavat Future't. |
| `src/sem.rs`            | Loendav signaal, luba lease ja ootav Future.                                 |
| `src/notify.rs`         | Ühekordne ja levitav teavitus.                                               |
| `src/oneshot.rs`        | Ühe väärtuse kanal.                                                          |
| `src/mpsc.rs`           | Piiratud mitme tootja ühe tarbija kanal.                                     |
| `examples/sync_core.rs` | Demo, mis käivitab kõik kuus primaati ühetuumalises kontekstis.              |

## Kasutus ja liides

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

Demo töötab deterministlikul ühetuumal, väljund on `sync: mutex 4, read sum 15, reader peak 3, rw 16, sem held 2, sem left 4, notify 3, oneshot 42, mpsc 8 in 4 batch, mpsc cap 2`.

## Liides

### Mutuaallukk

`Mutex<T>` pakub `new`, `try_lock`, `lock`, `is_locked`, `get_mut` ja `into_inner`. `lock` tagastab `MutexLockFut`-i, ootajad paigutatakse FIFO järjekorda; `MutexGuard` implementeerib `Deref`i ja `DerefMut`i, destrueerimisel antakse lukk edasi ahela algusesse. `Mutex` implementeerib ka `Default`i, `From<T>`i ja `Debug`i.

### Lugemiskirjutuslukk

`RwLock<T>` pakub `new`, `try_read`, `try_write`, `read`, `write`, `get_mut` ja `into_inner`. `RwLockReadFut` ja `RwLockWriteFut` toodavad vastavalt `RwLockReadGuard`i ja `RwLockWriteGuard`i. Kui järjekord pole tühi, ei lase uus lugija end esile; kirjutuslukku vabastamisel lastakse läbi ahela algusesse järjestikused lugijad.

### Signaal

`Semaphore::new` loob signaali, lubade ülempiir on `MAX_PERMIT`. `acquire(n)` tagastab `AcquireFut`-i, ootajad saavad luba FIFO järjekorras; `try_acquire(n)` tagastab kohe `SemaphorePermit`i või `TryAcquireError`u. `add_permit`, `forget_permit`, `available_permit`, `is_closed` ja `close` haldavad lubade arvu ja suletud olekut. `SemaphorePermit` pakub `cnt`, `forget`, `split` ja `merge`; destrueerimisel tagastatakse luba automaatselt.

### Teavitus

`Notify` pakub `new`, `notified`, `notify_one` ja `notify_waiter_li`. `notify_one` äratab ahela algusesse ootaja; ootajate puudumisel salvestab järgmise loa. `notify_waiter_li` levitab äratamise kõigile selle hetkeseisuga järjekoras ootajatele. `Notified` implementeerib `Future<Output = ()>`; `enable` võimaldab registreeruda eelnevalt, ilma äratajat pakkumata.

### Ühe väärtuse kanal

`oneshot::channel::<T>()` tagastab `(Sender<T>, Receiver<T>)`. `Sender::send` tarbib iseendast ja kirjutab ainsale väärtuse; `is_closed` ja `closed` küsitlevad või ootavad vastuvõtu suletud olekut. `Receiver` ise on `Future<Output = Result<T, RecvError>>`; `try_recv` ja `close` moodustavad sünkroonse teekonna.

### Mitme tootja ühe tarbija kanal

`mpsc::channel::<T>(cap)` tagastab kloonitava `Sender<T>` ja ainukese `Receiver<T>`; `cap` peab olema nullist suurem.

`Sender` pakub `send`, `try_send`, `is_closed`, `len`, `is_empty`, `capacity` ja `max_capacity`. Pufer eraldatakse alles esimesel saatmisel ja kasvatakse vajadusel `cap`-ni; kui koht on ammendatud, tagastab `send` `SendFut`-i ning peatab saatja FIFO järjekorras.

`Receiver` pakub `recv`, `recv_many`, `try_recv`, `close`, `is_closed`, `len`, `is_empty`, `capacity` ja `max_capacity`. `recv_many(out, limit)` liigutab korraga kuni `limit` väärtust ja tagastab arvu; tagasitulek `0` tähendab, et kanal on suletud ja tühjendatud või `limit` ise on null. `close` peatab uute väärtuste vastuvõtu ning äratab `SendError`-iga blokeeritud saatjad.

### Vead

`TryLockError::WouldBlock` tähendab, et mittenohendav lukustamine ebaõnnus. `TryAcquireError` eristab `Closed` ja `NoPermit`-i; `ClosedError` tähendab, et signaal on suletud. `TryRecvError` eristab `Empty` ja `Closed`-i; `RecvError` tähendab, et ühe väärtuse kanal on suletud. `SendError<T>` ja `TrySendError<T>` säilitavad saatmata väärtuse; viimane eristab `Full` ja `Closed`-i ning pakub `into_inner`i.
